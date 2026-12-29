/* SPDX-License-Identifier: GPL-2.0-only */
/*
 * Minimal Linux 4.19 compatibility layer for the OneSU kernel module.
 *
 * Included automatically by kernel/Kbuild when KSU_419=1 (auto-detected when
 * the target kernel is 4.19), via `-include $(KSU_KERNEL_DIR)/compat/linux419.h`.
 *
 * Differences vs. 5.10+ handled here:
 *   - copy_{to,from}_kernel_nofault   (5.8+) -> probe_kernel_{write,read}
 *   - copy_{to,from}_user_nofault     (5.8+) -> copy_{to,from}_user
 *   - task_work_add() third argument  (5.8+ TWA_RESUME) -> bool
 *   - fallthrough                      (4.20+) -> empty statement
 *   - strscpy_pad                      -> strscpy + zero padding
 *   - strncpy_from_user_nofault        -> strncpy_from_user
 *   - MODULE_IMPORT_NS                 -> empty macro
 *   - pmd_leaf / pud_leaf / __pmd_to_phys / __pud_to_phys -> 4.19 arm64 equivalents
 *
 * Adaptation approach based on the Linux 4.19 KernelSU LKM port in
 * https://github.com/Github-Oriented-Programmer/GhostLock-CVE-2026-43499-ZTE_A2322_4.19
 */
#ifndef __KSU_KCOMPAT419_H
#define __KSU_KCOMPAT419_H

#include <linux/version.h>
#include <linux/types.h>
#include <linux/errno.h>
#include <linux/string.h>
#include <linux/uaccess.h>
#include <linux/sched/task.h>
#include <linux/sched/signal.h>
#include <linux/task_work.h>

#if LINUX_VERSION_CODE < KERNEL_VERSION(5, 8, 0)

/* probe_kernel_write()/probe_kernel_read()：与 copy_*_kernel_nofault 语义一致 */
static inline long ksu_kcompat_copy_to_kernel_nofault(void *dst, const void *src, size_t size)
{
	return probe_kernel_write(dst, src, size);
}

static inline long ksu_kcompat_copy_from_kernel_nofault(void *dst, const void *src, size_t size)
{
	return probe_kernel_read(dst, src, size);
}

#define copy_to_kernel_nofault(dst, src, size)   ksu_kcompat_copy_to_kernel_nofault((dst), (src), (size))
#define copy_from_kernel_nofault(dst, src, size) ksu_kcompat_copy_from_kernel_nofault((dst), (src), (size))

/* 4.19: int task_work_add(struct task_struct *task, struct callback_head *twork, bool notify) */
#ifndef TWA_RESUME
#define TWA_RESUME true
#endif
#ifndef TWA_NONE
#define TWA_NONE false
#endif

#endif /* < 5.8 */

#ifndef MODULE_IMPORT_NS
#define MODULE_IMPORT_NS(x)
#endif

#ifndef fallthrough
#define fallthrough do { } while (0)
#endif

#ifndef strscpy_pad
static inline size_t ksu_kcompat_strscpy_pad(char *dst, const char *src, size_t count)
{
	ssize_t r;
	if (!count)
		return 0;
	r = strscpy(dst, src, count);
	if (r < 0) {
		r = (ssize_t)count - 1;
		dst[r] = 0;
	}
	memset(dst + r, 0, count - (size_t)r);
	return (size_t)r;
}
#define strscpy_pad(dst, src, count) ksu_kcompat_strscpy_pad((dst), (src), (count))
#endif

#ifndef strncpy_from_user_nofault
#define strncpy_from_user_nofault(dst, src, n) strncpy_from_user((dst), (const char __user *)(src), (n))
#endif

#ifndef copy_from_user_nofault
#define copy_from_user_nofault(dst, src, size) (copy_from_user((dst), (src), (size)) ? -EFAULT : 0)
#endif
#ifndef copy_to_user_nofault
#define copy_to_user_nofault(dst, src, size) (copy_to_user((dst), (src), (size)) ? -EFAULT : 0)
#endif




/* 4.19 arm64 没有 pmd_leaf/pud_leaf/__pmd_to_phys/__pud_to_phys（5.x 才有）；
 * patch_memory 的 phys_from_virt 需要它们，否则 #if defined(pmd_leaf) 整块被跳过，
 * 遇到 2MB section 映射会在 pmd_bad 处返回 -ENOENT（实测 sys_call_table 补丁失败 -2）。 */
#ifndef pmd_leaf
#ifdef pmd_sect
#define pmd_leaf(pmd) pmd_sect(pmd)
#endif
#endif
#ifndef pud_leaf
#ifdef pud_sect
#define pud_leaf(pud) pud_sect(pud)
#endif
#endif
#ifndef __pmd_to_phys
#define __pmd_to_phys(pmd) ((phys_addr_t)(pmd_val(pmd) & PTE_ADDR_MASK))
#endif
#ifndef __pud_to_phys
#define __pud_to_phys(pud) ((phys_addr_t)(pud_val(pud) & PTE_ADDR_MASK))
#endif

#endif /* __KSU_KCOMPAT419_H */
