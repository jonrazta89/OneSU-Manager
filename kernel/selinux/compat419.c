// SPDX-License-Identifier: GPL-2.0-only
/*
 * Linux 4.19 SELinux compatibility layer for KernelSU.
 *
 * KernelSU's runtime sepolicy patching (selinux/rules.c + selinux/sepolicy.c)
 * depends on SELinux internal structures (selinux_policy, policydb, avtab)
 * that changed significantly after Linux 4.19. On 4.19 we do not patch the
 * running policy: the SELinux domain is switched only if the requested
 * context already exists, otherwise the current domain is kept.
 *
 * Adaptation approach based on the Linux 4.19 KernelSU LKM port in
 * https://github.com/Github-Oriented-Programmer/GhostLock-CVE-2026-43499-ZTE_A2322_4.19
 */
#include <linux/capability.h>
#include <linux/cred.h>
#include <linux/errno.h>
#include <linux/fs.h>
#include <linux/kernel.h>
#include <linux/security.h>
#include <linux/string.h>
#include <linux/types.h>
#include <linux/uaccess.h>

#include "ksu.h"
#include "objsec.h"
#include "selinux/selinux.h"
#include "selinux/sepolicy.h"

u32 ksu_file_sid;

static int ksu_transive_to_domain(const char *domain, struct cred *cred, bool clear_exec_sid)
{
    struct task_security_struct *tsec;
    u32 sid = 0;
    int err;

    if (!cred)
        return -EINVAL;
    tsec = cred->security;
    if (!tsec) {
        pr_err("4.19: cred->security is NULL\n");
        return -EINVAL;
    }
    if (!domain || !domain[0])
        return -EINVAL;

    err = security_secctx_to_secid(domain, strlen(domain), &sid);
    if (err) {
        pr_info("4.19: selinux domain %s unavailable (%d), keep current sid\n", domain, err);
        return err;
    }

    tsec->sid = sid;
    tsec->create_sid = 0;
    tsec->keycreate_sid = 0;
    tsec->sockcreate_sid = 0;
    if (clear_exec_sid)
        tsec->exec_sid = 0;
    pr_info("4.19: cred %px -> %s (sid=%u)\n", cred, domain, sid);
    return 0;
}

void setup_selinux(const char *domain, struct cred *cred)
{
    if (ksu_transive_to_domain(domain, cred, false))
        pr_info("4.19: setup_selinux(%s) skipped, cred domain unchanged\n", domain ? domain : "(null)");
}

void setenforce(bool enforce)
{
    /* Keep the SELinux state untouched: without runtime sepolicy patching the
     * module relies on the jailbreak having SELinux permissive. */
    (void)enforce;
}

bool getenforce(void)
{
    /* Report permissive so late-load does not switch SELinux back to enforcing
     * before the (unpatched) policy could allow the ksu domain. */
    return false;
}

void cache_sid(void)
{
}

bool is_task_ksu_domain(const struct cred *cred)
{
    (void)cred;
    return false;
}

bool is_ksu_domain(void)
{
    return false;
}

bool is_zygote(const struct cred *cred)
{
    (void)cred;
    return false;
}

bool is_init(const struct cred *cred)
{
    (void)cred;
    return false;
}

bool is_adbd(const struct cred *cred)
{
    (void)cred;
    return false;
}

void apply_kernelsu_rules()
{
}

int handle_sepolicy(void __user *user_data, u64 data_len)
{
    (void)user_data;
    (void)data_len;
    return -EOPNOTSUPP;
}

void setup_ksu_cred()
{
    struct cred *c = ksu_cred;
    if (!c)
        return;
    c->uid.val = 0;
    c->gid.val = 0;
    c->suid.val = 0;
    c->sgid.val = 0;
    c->euid.val = 0;
    c->egid.val = 0;
    c->fsuid.val = 0;
    c->fsgid.val = 0;
    c->securebits = 0;
    c->cap_inheritable = CAP_FULL_SET;
    c->cap_permitted = CAP_FULL_SET;
    c->cap_effective = CAP_FULL_SET;
    c->cap_bset = CAP_FULL_SET;
    c->cap_ambient = CAP_FULL_SET;
    pr_info("4.19: ksu_cred forced to root\n");
    ksu_transive_to_domain(KERNEL_SU_CONTEXT, c, false);
}

void escape_to_root_for_adb_root()
{
}

struct inode_security_struct *ksu_selinux_inode(const struct inode *inode)
{
    (void)inode;
    return NULL;
}

struct superblock_security_struct *ksu_selinux_superblock(const struct super_block *sb)
{
    (void)sb;
    return NULL;
}

/* sepolicy.h stubs */
struct selinux_policy *ksu_dup_sepolicy(struct selinux_policy *old_pol)
{
    (void)old_pol;
    return NULL;
}

void ksu_destroy_sepolicy(struct selinux_policy *orig)
{
    (void)orig;
}

bool ksu_type(struct policydb *db, const char *name, const char *attr)
{
    (void)db;
    (void)name;
    (void)attr;
    return false;
}

bool ksu_attribute(struct policydb *db, const char *name)
{
    (void)db;
    (void)name;
    return false;
}

bool ksu_permissive(struct policydb *db, const char *type)
{
    (void)db;
    (void)type;
    return false;
}

bool ksu_enforce(struct policydb *db, const char *type)
{
    (void)db;
    (void)type;
    return false;
}

bool ksu_typeattribute(struct policydb *db, const char *type, const char *attr)
{
    (void)db;
    (void)type;
    (void)attr;
    return false;
}

bool ksu_exists(struct policydb *db, const char *type)
{
    (void)db;
    (void)type;
    return false;
}

int ksu_type_is_original(struct policydb *db, u32 policy_generation, u32 type_value)
{
    (void)db;
    (void)policy_generation;
    (void)type_value;
    return -1;
}

bool ksu_set_original_types(struct policydb *db, struct policydb *orig_db, u32 policy_generation)
{
    (void)db;
    (void)orig_db;
    (void)policy_generation;
    return false;
}

bool ksu_advance_original_types(struct policydb *db, struct policydb *old_db, u32 old_policy_generation,
                                u32 policy_generation)
{
    (void)db;
    (void)old_db;
    (void)old_policy_generation;
    (void)policy_generation;
    return false;
}

bool ksu_allow(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *perm)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)perm;
    return false;
}

bool ksu_deny(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *perm)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)perm;
    return false;
}

bool ksu_auditallow(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *perm)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)perm;
    return false;
}

bool ksu_dontaudit(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *perm)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)perm;
    return false;
}

bool ksu_allowxperm(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *range)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)range;
    return false;
}

bool ksu_auditallowxperm(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *range)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)range;
    return false;
}

bool ksu_dontauditxperm(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *range)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)range;
    return false;
}

bool ksu_type_transition(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *def,
                         const char *obj)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)def;
    (void)obj;
    return false;
}

bool ksu_type_change(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *def)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)def;
    return false;
}

bool ksu_type_member(struct policydb *db, const char *src, const char *tgt, const char *cls, const char *def)
{
    (void)db;
    (void)src;
    (void)tgt;
    (void)cls;
    (void)def;
    return false;
}

bool ksu_genfscon(struct policydb *db, const char *fs_name, const char *path, const char *ctx)
{
    (void)db;
    (void)fs_name;
    (void)path;
    (void)ctx;
    return false;
}
