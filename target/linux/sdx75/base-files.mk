# SDX75 is a downstream target without an upstream target or kmod feed.
# Keep the signed release feeds for the selected userspace ABI only.
ifeq ($(CONFIG_USE_APK),y)
  define FeedSourcesAppendAPK
	( echo '%U/packages/%A/base/packages.adb'; \
	  $(foreach feed,$(FEEDS_AVAILABLE),$(if $(CONFIG_FEED_$(feed)),echo '$(if $(filter m,$(CONFIG_FEED_$(feed))),# )%U/packages/%A/$(feed)/packages.adb';)) \
	) >> $(1)
  endef
endif
