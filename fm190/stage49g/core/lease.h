/* Serialized by the interface worker. Never free queues while ownership is unresolved. */
static inline int fm_release(unsigned int *state, struct ipa_eth_client *ec, struct ipa_eth_intf_info *ii)
{
 int rc;
 if (*state & ~3U) return -EINVAL;
 if (*state & 1) {
  rc = ipa_eth_client_disconn_pipes(ec);
  if (rc) return rc;
  *state &= ~1U;
 }
 if (*state & 2) {
  rc = ipa_eth_client_unreg_intf(ii);
  if (rc) return rc;
  *state &= ~2U;
 }
 return 0;
}
static inline int fm_claim(unsigned int *state, struct ipa_eth_client *ec, struct ipa_eth_intf_info *ii, unsigned int mbps)
{
 struct ipa_eth_perf_profile p = {.max_supported_bw_mbps = mbps};
 int rc;
 if (*state) return -EBUSY;
 if (!mbps) return -EINVAL;
 rc = ipa_eth_client_conn_pipes(ec);
 if (rc) return rc;
 *state = 1;
 rc = ipa_eth_client_set_perf_profile(ec, &p);
 if (!rc) {
  ii->client = ec;
  ii->is_conn_evt = true;
  rc = ipa_eth_client_reg_intf(ii);
  if (!rc) { *state = 3; return 0; }
 }
 return fm_release(state,ec,ii) ? -EUCLEAN : rc;
}
