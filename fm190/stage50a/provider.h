/* SPDX-License-Identifier: GPL-2.0-only */
#ifndef FM50_PROVIDER_H
#define FM50_PROVIDER_H
#include <linux/ipa_eth.h>
struct fm_evidence;
struct fm_ops;
struct iommu_domain;
struct fm_word { u32 off, val; };
struct fm_batch { struct fm_word words[16]; u32 count; };
struct fm_door { u64 pa; u32 val; };

/* Immutable singleton, permanent lifetime. Callbacks must not reenter ops.
 * sg[RX,TX] are fresh private peer tables, never the NIC's live tables.
 * power(true) leaves source masked and DMA idle. Failed power-on is atomic.
 * queue(true) and program() may partially succeed; queue(false) drains,
 * program() keeps source masked and DMA idle; reset() undoes partial programming. Inverses must be retryable. IRQ
 * callbacks never acquire provider mutex; fault only schedules recovery.
 * bind/perf failures are atomic; power-off releases the performance vote.
 * Unbind is software-only after disconnect, matching lease.h.
 */
struct fm_backend {
	void *ctx;
	struct device *dev;
	struct iommu_domain *domain;
	struct sg_table *sg[2];
	u32 event[2];
	int irq;
	bool (*pending_ack)(void *);
	void (*fault)(void *);
	int (*power)(void *, bool);
	/* Verify actual mapped coverage for both rings and every data buffer. */
	int (*coverage)(void *, const struct ipa_eth_client *);
	int (*program)(void *, const struct fm_batch *, struct fm_door *);
	int (*reset)(void *);
	int (*mask)(void *, bool);
	int (*queue)(void *, bool);
	int (*perf)(void *, u32);
	int (*interface)(void *, struct ipa_eth_intf_info *, bool);
	int (*config)(void *, struct ipa_eth_config *);
	int (*ready)(void *, struct ipa_eth_ready *, bool);
};
extern const struct fm_ops fm_provider_ops;
int fm_provider_attach(const struct fm_backend *, const struct fm_evidence *);
#endif
