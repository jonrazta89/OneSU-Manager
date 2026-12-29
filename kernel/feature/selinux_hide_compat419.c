// SPDX-License-Identifier: GPL-2.0-only
/* Linux 4.19: SELinux hide is not available (no runtime sepolicy patching). */
#include "feature/selinux_hide.h"

void ksu_selinux_hide_init()
{
}

void ksu_selinux_hide_exit()
{
}

void ksu_selinux_hide_drop_backup_if_unused()
{
}

void ksu_selinux_hide_handle_second_stage()
{
}

void ksu_selinux_hide_handle_post_fs_data()
{
}
