// Minimal Kbuild bridge; no kernel state is retained by Tick.
// SPDX-License-Identifier: GPL-2.0
#include <linux/errno.h>
#include <linux/init.h>
#include <linux/module.h>
#include <linux/types.h>

extern int tick_packet_init(u8 *packet);
extern u32 tick_checksum(const u8 *packet);

static int __init tick_probe_init(void)
{
    u8 packet[8] = {0};
    if (tick_packet_init(packet) != 0 || tick_checksum(packet) != 28)
        return -EINVAL;
    pr_info("tick_probe: freestanding Tick checksum passed\n");
    return 0;
}

static void __exit tick_probe_exit(void)
{
    pr_info("tick_probe: unloaded\n");
}

module_init(tick_probe_init);
module_exit(tick_probe_exit);
MODULE_LICENSE("GPL");
MODULE_DESCRIPTION("Tick freestanding C ABI integration probe");
