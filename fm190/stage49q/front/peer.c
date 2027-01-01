// SPDX-License-Identifier: GPL-2.0-only
/* Only map a fresh SG table owned by the caller. Do not remap live r8125 buffers. */
#include <linux/dma-mapping.h>
#include <linux/iommu.h>
#include <linux/pm_runtime.h>
#include "peer.h"
int fm_peer_map(struct fm_peer *p,struct device *d,struct sg_table *t,struct iommu_domain *domain)
{
 struct scatterlist *s; unsigned int i; int rc;
 if (!p || p->d || !d || !t || !t->sgl || !t->orig_nents || !domain || domain!=iommu_get_domain_for_dev(d) || !(domain->type & __IOMMU_DOMAIN_DMA_API)) return -EINVAL;
 rc=pm_runtime_resume_and_get(d); if(rc<0)return rc;
 rc=dma_map_sgtable(d,t,DMA_BIDIRECTIONAL,0);if(rc)goto put;
 rc=-ERANGE;
 if (!t->nents || domain!=iommu_get_domain_for_dev(d))goto undo;
 for_each_sgtable_dma_sg(t,s,i){dma_addr_t a=sg_dma_address(s);u64 len=sg_dma_len(s);
 if(!a||!len||a>=BIT_ULL(40)||len>BIT_ULL(40)-a)goto undo;
 if(!iommu_iova_to_phys(domain,a)||!iommu_iova_to_phys(domain,a+len-1))goto undo;}
 p->d=d;p->sg=t;p->domain=domain;return 0;
undo:dma_unmap_sgtable(d,t,DMA_BIDIRECTIONAL,0);
put:pm_runtime_put(d);return rc;
}
int fm_peer_drop(struct fm_peer *p,bool drained){if(!p||!p->d)return -EINVAL;
 if(!drained||p->domain!=iommu_get_domain_for_dev(p->d))return -EBUSY;
 dma_unmap_sgtable(p->d,p->sg,DMA_BIDIRECTIONAL,0);pm_runtime_put(p->d);memset(p,0,sizeof(*p));return 0;}
