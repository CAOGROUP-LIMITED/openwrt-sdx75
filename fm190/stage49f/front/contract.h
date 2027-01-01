/* ABI-checked callback table, no physical implementation supplied. */
struct fm_evidence { bool board, rtk, smmu, gsi, uc, power, rings, recovery; };
struct fm_ops {
 typeof(&ipa_eth_client_conn_pipes) connect;
 typeof(&ipa_eth_client_disconn_pipes) disconnect;
 typeof(&ipa_eth_client_reg_intf) bind;
 typeof(&ipa_eth_client_set_perf_profile) perf;
 typeof(&ipa_eth_client_unreg_intf) unbind;
 typeof(&ipa_eth_get_config_type) config;
 typeof(&ipa_eth_register_ready_cb) reg;
 typeof(&ipa_eth_unregister_ready_cb) unreg;
};
int fm_attach(const struct fm_ops *, const struct fm_evidence *);
