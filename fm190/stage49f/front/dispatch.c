// SPDX-License-Identifier: GPL-2.0-only
/* Build-only, single immutable provider. Do not substitute GPI for Realtek GSI.
 * No provider is bundled. The ABI remains unavailable without the board contract.
 * An eventual provider belongs to the same link unit and outlives the frontend.
 */
#include <linux/module.h>
#include <linux/ipa_eth.h>
#include <linux/mutex.h>
#include "contract.h"
static DEFINE_MUTEX(lock);
static const struct fm_ops *provider;
int fm_attach(const struct fm_ops *p, const struct fm_evidence *ev)
{
 int rc = 0;
 if (!p || !ev || !p->reg || !p->unreg || !p->connect || !p->disconnect ||
     !p->bind || !p->unbind || !p->perf || !p->config) return -EINVAL;
 if (!ev->board || !ev->rtk || !ev->smmu || !ev->gsi || !ev->uc || !ev->power || !ev->rings || !ev->recovery) return -EOPNOTSUPP;
 mutex_lock(&lock);
 if (provider) rc = -EBUSY;
 else smp_store_release(&provider, p);
 mutex_unlock(&lock);
 return rc;
}
#define CALL(field,...) do { const struct fm_ops *ops = smp_load_acquire(&provider); \
 if (!ops) return -ENODEV; \
 return ops->field(__VA_ARGS__); } while (0)
static bool supported(const struct ipa_eth_client *c)
{
 return c && c->client_type == IPA_ETH_CLIENT_RTK8125B && !c->inst_id && !c->test;
}
int ipa_eth_register_ready_cb(struct ipa_eth_ready *r)
{
 if (!r || !r->notify) return -EINVAL;
 r->is_eth_ready = false;
 CALL(reg,r);
}
int ipa_eth_unregister_ready_cb(struct ipa_eth_ready *r)
{
 if (!r) return -EINVAL;
 CALL(unreg,r);
}
int ipa_eth_client_conn_pipes(struct ipa_eth_client *c)
{
 if (!supported(c) || list_empty(&c->pipe_list)) return -EINVAL;
 CALL(connect,c);
}
int ipa_eth_client_disconn_pipes(struct ipa_eth_client *c)
{
 if (!supported(c)) return -EINVAL;
 CALL(disconnect,c);
}
int ipa_eth_client_reg_intf(struct ipa_eth_intf_info *i)
{
 if (!i || !supported(i->client)) return -EINVAL;
 CALL(bind,i);
}
int ipa_eth_client_unreg_intf(struct ipa_eth_intf_info *i)
{
 if (!i || !supported(i->client)) return -EINVAL;
 CALL(unbind,i);
}
int ipa_eth_client_set_perf_profile(struct ipa_eth_client *c, struct ipa_eth_perf_profile *p)
{
 if (!supported(c) || !p) return -EINVAL;
 CALL(perf,c,p);
}
int ipa_eth_get_config_type(enum ipa_eth_client_type c, int idx, struct ipa_eth_config *out)
{
 if (c != IPA_ETH_CLIENT_RTK8125B || idx || !out) return -EINVAL;
 CALL(config,c,idx,out);
}
/* Reject manual insertion even with a valid interface. */
static int __init lab_only(void) { return -EOPNOTSUPP; }
module_init(lab_only);
MODULE_LICENSE("GPL");
EXPORT_SYMBOL_GPL(ipa_eth_client_conn_pipes);
EXPORT_SYMBOL_GPL(ipa_eth_client_disconn_pipes);
EXPORT_SYMBOL_GPL(ipa_eth_client_reg_intf);
EXPORT_SYMBOL_GPL(ipa_eth_client_set_perf_profile);
EXPORT_SYMBOL_GPL(ipa_eth_client_unreg_intf);
EXPORT_SYMBOL_GPL(ipa_eth_get_config_type);
EXPORT_SYMBOL_GPL(ipa_eth_register_ready_cb);
EXPORT_SYMBOL_GPL(ipa_eth_unregister_ready_cb);
