// SPDX-License-Identifier: GPL-2.0-only
/* 0.10.0-dev: offline only. No initcall, exported symbols or hardware backend. */
#include <linux/module.h>
#include <linux/mutex.h>
#include "provider.h"
#include "contract.h"
#include "peer.h"

struct fm_request {
	u64 bar, bar_len, ring, first;
	u32 slots, size, queue, tx, event, mode;
};
static_assert(sizeof(struct fm_request) == 56);
static_assert(sizeof(struct fm_word) == 8);
extern int fm_words(const struct fm_request *, struct fm_word *, size_t);

static DEFINE_MUTEX(fm_lock);
/* Keep the offline coordination path inspectable even with the gate folded.
 * Publication and all session access are serialized by fm_lock. */
static const struct fm_backend *volatile backend;
enum fm_stage { FM50_IDLE, FM50_POWERED, FM50_RX_MAP, FM50_TX_MAP, FM50_PROGRAMMED, FM50_IRQ_HELD, FM50_UNMASKED, FM50_RUNNING };
static struct {
	struct ipa_eth_client *owner;
	struct ipa_eth_client_pipe_info *pipe[2];
	struct ipa_eth_intf_info *bound;
	struct fm_peer peer[2];
	struct fm_irq irq;
	enum fm_stage stage;
	bool closing, voted;
} session;

/* A failed inverse keeps this and all lower stages pinned for disconnect retry. */
static int unwind(void)
{
	const struct fm_backend *b = backend;
	int rc;

	session.closing = true;
	while (session.stage != FM50_IDLE) {
		switch (session.stage) {
		case FM50_RUNNING: rc = b->queue(b->ctx, false); break;
		case FM50_UNMASKED: rc = b->mask(b->ctx, true); break;
		case FM50_IRQ_HELD: rc = fm_irq_stop(&session.irq, true); break;
		case FM50_PROGRAMMED: rc = b->reset(b->ctx); break;
		case FM50_TX_MAP: rc = fm_peer_drop(&session.peer[1], true); break;
		case FM50_RX_MAP: rc = fm_peer_drop(&session.peer[0], true); break;
		case FM50_POWERED: rc = b->power(b->ctx, false); break;
		default: return -EUCLEAN;
		}
		if (rc)
			return rc;
		session.stage--;
	}
	for (int i = 0; i < 2; i++) {
		session.pipe[i]->info.db_pa = 0;
		session.pipe[i]->info.db_val = 0;
		session.pipe[i] = NULL;
	}
	session.owner = NULL;
	session.voted = false;
	session.closing = false;
	return 0;
}

static int prepare_pair(struct ipa_eth_client *c, struct fm_batch *batch,
			struct ipa_eth_client_pipe_info **pipes)
{
	struct ipa_eth_client_pipe_info *p;
	unsigned int count = 0;

	if (!c || c->client_type != IPA_ETH_CLIENT_RTK8125B || c->inst_id || c->test)
		return -EINVAL;
	list_for_each_entry(p, &c->pipe_list, link) {
		struct ipa_eth_pipe_setup_info *s = &p->info;
		struct ipa_eth_realtek_setup_info *h = &s->client_info.rtk;
		unsigned int i = p->dir == IPA_ETH_PIPE_DIR_TX;
		u32 n = s->data_buff_list_size;
		struct fm_request r;
		int len;

		if (++count > 2 || pipes[i] || (!i && p->dir != IPA_ETH_PIPE_DIR_RX) ||
		    p->client_info != c || p->traffic_type != IPA_ETH_PIPE_BEST_EFFORT ||
		    !s->is_transfer_ring_valid || s->is_buffer_pool_valid ||
		    !s->data_buff_list || n < 2 || n > 4096 || s->transfer_ring_size != n * 32 ||
		    h->dest_tail_ptr_offs != (i ? 0x2800ULL + 4 * h->queue_number : 0) ||
		    h->num_queues_enabled || s->db_pa || s->db_val)
			return -EINVAL;
		for (int j = 0; j < 2; j++)
			if (backend->sg[j] == s->transfer_ring_sgt ||
			    backend->sg[j] == s->buffer_pool_base_sgt)
				return -EINVAL;
		r = (struct fm_request){ h->bar_addr, h->bar_size, s->transfer_ring_base,
			s->data_buff_list[0].iova, n, s->fix_buffer_size,
			h->queue_number, i, backend->event[i], 0 };
		len = fm_words(&r, batch[i].words, 16);
		if (len != (i ? 15 : 14))
			return len < 0 ? len : -EINVAL;
		for (u32 j = 0; j < n; j++) {
			u64 a = s->data_buff_list[j].iova;

			if (!a || a > (1ULL << 40) - r.size || (a & (r.size - 1)))
				return -EINVAL;
		}
		batch[i].count = len;
		pipes[i] = p;
	}
	if (count != 2 || pipes[0]->info.client_info.rtk.bar_addr !=
	    pipes[1]->info.client_info.rtk.bar_addr ||
	    pipes[0]->info.client_info.rtk.bar_size != pipes[1]->info.client_info.rtk.bar_size)
		return -EINVAL;
	return 0;
}

/* connect failure gives lease.h NO ownership. Reserve only the validated
 * descriptors here; defer every fallible acquisition until perf(), when
 * lease bit 0 is set and fm_release can retry even a failed rollback.
 */
static int reserve(struct ipa_eth_client *c)
{
	struct ipa_eth_client_pipe_info *pipes[2] = {};
	struct fm_batch batch[2] = {};
	int rc;

	if (session.owner || session.bound)
		return -EBUSY;
	rc = prepare_pair(c, batch, pipes);
	if (rc)
		return rc;
	session.owner = c;
	session.pipe[0] = pipes[0];
	session.pipe[1] = pipes[1];
	return 0;
}

static int activate(struct ipa_eth_client *c, struct ipa_eth_perf_profile *profile)
{
	const struct fm_backend *b = backend;
	struct ipa_eth_client_pipe_info *pipes[2] = {};
	struct fm_batch batch[2] = {};
	struct fm_door door[2] = {};
	int rc;

	if (!c || c != session.owner || session.closing || !profile ||
	    !profile->max_supported_bw_mbps)
		return -EINVAL;
	if (session.stage == FM50_RUNNING)
		return b->perf(b->ctx, profile->max_supported_bw_mbps);
	rc = prepare_pair(c, batch, pipes);
	if (rc || pipes[0] != session.pipe[0] || pipes[1] != session.pipe[1])
		return rc ? rc : -EINVAL;
	rc = b->power(b->ctx, true);
	if (rc)
		return rc;
	session.stage = FM50_POWERED;
	for (int i = 0; i < 2; i++) {
		rc = fm_peer_map(&session.peer[i], b->dev, b->sg[i], b->domain);
		if (rc)
			goto failed;
		session.stage++;
	}
	rc = b->coverage(b->ctx, c);
	if (rc)
		goto failed;
	session.stage = FM50_PROGRAMMED;
	rc = b->program(b->ctx, batch, door);
	if (rc)
		goto failed;
	if (!door[0].pa || !door[1].pa || ((door[0].pa | door[1].pa) & 3)) {
		rc = -EINVAL;
		goto failed;
	}
	session.irq = (struct fm_irq){ .ctx = b->ctx, .pending_ack = b->pending_ack,
				      .fault = b->fault };
	rc = fm_irq_start(&session.irq, b->irq);
	if (rc)
		goto failed;
	session.stage = FM50_IRQ_HELD;
	rc = b->perf(b->ctx, profile->max_supported_bw_mbps);
	if (rc)
		goto failed;
	session.stage = FM50_UNMASKED;
	rc = b->mask(b->ctx, false);
	if (rc)
		goto failed;
	session.stage = FM50_RUNNING;
	rc = b->queue(b->ctx, true);
	if (rc)
		goto failed;
	for (int i = 0; i < 2; i++) {
		pipes[i]->info.db_pa = door[i].pa;
		pipes[i]->info.db_val = door[i].val;
	}
	session.voted = true;
	return 0;
failed:
	/* Keep reservation until caller acknowledges via disconnect. */
	session.closing = true;
	return rc;
}

static int release_pair(struct ipa_eth_client *c)
{
	return c && session.owner == c ? unwind() : -EINVAL;
}

static int add_intf(struct ipa_eth_intf_info *i)
{
	int rc;

	if (!i || !i->is_conn_evt || i->client != session.owner || !session.voted ||
	    session.closing || session.bound)
		return -EINVAL;
	rc = backend->interface(backend->ctx, i, true);
	if (!rc)
		session.bound = i;
	return rc;
}

static int del_intf(struct ipa_eth_intf_info *i)
{
	int rc;

	if (!i || i != session.bound || session.owner)
		return -EINVAL;
	rc = backend->interface(backend->ctx, i, false);
	if (!rc)
		session.bound = NULL;
	return rc;
}

#define FM_CALL(expr) do { \
	int rc; \
	mutex_lock(&fm_lock); \
	rc = backend ? (expr) : -EOPNOTSUPP; \
	mutex_unlock(&fm_lock); \
	return rc; \
} while (0)
static int fm_connect(struct ipa_eth_client *c) { FM_CALL(reserve(c)); }
static int fm_disconnect(struct ipa_eth_client *c) { FM_CALL(release_pair(c)); }
static int fm_perf(struct ipa_eth_client *c, struct ipa_eth_perf_profile *p)
{
	FM_CALL(activate(c, p));
}
static int fm_bind(struct ipa_eth_intf_info *i) { FM_CALL(add_intf(i)); }
static int fm_unbind(struct ipa_eth_intf_info *i) { FM_CALL(del_intf(i)); }
static int fm_config(enum ipa_eth_client_type t, int id, struct ipa_eth_config *cfg)
{
	FM_CALL(t == IPA_ETH_CLIENT_RTK8125B && !id && cfg ?
		backend->config(backend->ctx, cfg) : -EINVAL);
}
static int fm_reg(struct ipa_eth_ready *r)
{
	FM_CALL(r && r->notify ? backend->ready(backend->ctx, r, true) : -EINVAL);
}
static int fm_unreg(struct ipa_eth_ready *r)
{
	FM_CALL(r ? backend->ready(backend->ctx, r, false) : -EINVAL);
}
const struct fm_ops fm_provider_ops = {
	.connect = fm_connect, .disconnect = fm_disconnect, .perf = fm_perf,
	.bind = fm_bind, .unbind = fm_unbind, .config = fm_config,
	.reg = fm_reg, .unreg = fm_unreg,
};

int fm_provider_attach(const struct fm_backend *b, const struct fm_evidence *ev)
{
	int rc;

	/* No kernel opt-in, including with forged evidence or host test flags. */
#if defined(__KERNEL__) || !defined(FM50_HOST_MOCK)
	return -EOPNOTSUPP;
#endif
	if (!b || !ev || !b->dev || !b->domain || !b->sg[0] || !b->sg[1] ||
	    b->sg[0] == b->sg[1] || b->event[0] == b->event[1] || b->irq <= 0 ||
	    !b->pending_ack || !b->fault || !b->power || !b->coverage || !b->program ||
	    !b->reset || !b->mask || !b->queue || !b->perf || !b->interface ||
	    !b->config || !b->ready)
		return -EINVAL;
	mutex_lock(&fm_lock);
	if (backend) {
		rc = -EBUSY;
	} else {
		backend = b;
		rc = fm_attach(&fm_provider_ops, ev);
		if (rc)
			backend = NULL;
	}
	mutex_unlock(&fm_lock);
	return rc;
}