// SPDX-License-Identifier: GPL-2.0-only
#include "peer.h"
static irqreturn_t top(int n,void *arg){struct fm_irq *x=arg;return x->pending_ack(x->ctx)?IRQ_WAKE_THREAD:IRQ_NONE;}
static irqreturn_t threaded(int n,void *arg){struct fm_irq *x=arg;x->fault(x->ctx);return IRQ_HANDLED;}
int fm_irq_start(struct fm_irq *x,int n){int rc;
 if(!x||n<=0||!x->pending_ack||!x->fault||x->active)return -EINVAL;
 x->num=n;rc=request_threaded_irq(n,top,threaded,IRQF_ONESHOT,"fm190-gsi-error",x);
 if(!rc)x->active=true;
 return rc;}
int fm_irq_stop(struct fm_irq *x,bool source_masked){if(!x||!x->active)return -EINVAL;
 if(!source_masked)return -EBUSY;
 synchronize_irq(x->num);free_irq(x->num,x);x->active=false;return 0;}
