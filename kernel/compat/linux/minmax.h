#ifndef _KSU_COMPAT_LINUX_MINMAX_H
#define _KSU_COMPAT_LINUX_MINMAX_H
/* Linux 4.19 has no linux/minmax.h; min/max/clamp live in linux/kernel.h */
#include <linux/kernel.h>
#endif
