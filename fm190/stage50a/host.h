/* ABI declarations only, injected into host compilation. */
#include <errno.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <assert.h>
typedef uint64_t u64, dma_addr_t, phys_addr_t;
typedef uint32_t u32;
typedef uint16_t u16;
typedef uint8_t u8;
struct list_head { struct list_head *next, *prev; };
struct device; struct sg_table; struct net_device;
#define list_for_each_entry(p,h,m) for (struct list_head *it=(h)->next; it!=(h) && ((p)=(void *)((char *)it - offsetof(typeof(*p),m))); it=it->next)
#define DEFINE_MUTEX(n) int n
#define __packed __attribute__((packed))
#define mutex_lock(l) assert(!(*(l))++)
#define mutex_unlock(l) assert((*(l))-- == 1)
#define smp_store_release(p,v) (*(p)=(v))
#define smp_load_acquire(p) (*(p))
#define list_empty(h) ((h)->next==(h))
#define __init
#define module_init(f) _Static_assert(sizeof(&f)>0, "init")
#define MODULE_LICENSE(s)
#define EXPORT_SYMBOL_GPL(s)
