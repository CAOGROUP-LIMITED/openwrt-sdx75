#include <linux/interrupt.h>
struct fm_peer {struct device *d;struct sg_table *sg;struct iommu_domain *domain;};
int fm_peer_map(struct fm_peer *,struct device *,struct sg_table *,struct iommu_domain *);
int fm_peer_drop(struct fm_peer *,bool);
/* Dedicated GSI error IRQ only, never a borrowed Ethernet MSI-X vector. */
struct fm_irq {int num;bool active;bool (*pending_ack)(void *);void (*fault)(void *);void *ctx;};
int fm_irq_start(struct fm_irq *,int);
int fm_irq_stop(struct fm_irq *,bool);
