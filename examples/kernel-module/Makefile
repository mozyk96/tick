# External Kbuild integration for x86-64 only.
# Use matching configured Linux kernel headers and an existing Tick compiler.
ifneq ($(KERNELRELEASE),)
obj-m += tick_probe.o
tick_probe-y := bridge.o tick_core.o
targets += tick_core.o
TICK ?= $(abspath $(src)/../../bin/tick)
TICK_ROOT := $(abspath $(src)/../..)
PYTHON3 ?= python3
TICK_PREFLIGHT := $(TICK_ROOT)/bootstrap/verify_kernel_object.py
quiet_cmd_tick = TICK    $@
      cmd_tick = rm -f "$@"; TICK_STDLIB="$(TICK_ROOT)/stdlib" "$(TICK)" emit-library-object "$(src)/../freestanding.tk" "$@" --target x86_64-linux-gnu && $(PYTHON3) "$(TICK_PREFLIGHT)" "$@" || { rm -f "$@"; exit 1; }
$(obj)/tick_core.o: $(src)/../freestanding.tk $(TICK) $(TICK_PREFLIGHT) $(TICK_ROOT)/bootstrap/seed/SHA256SUMS FORCE
	$(call if_changed,tick)
else
KDIR ?= /lib/modules/$(shell uname -r)/build
.PHONY: all clean
all:
	$(MAKE) -C "$(KDIR)" M="$(CURDIR)" modules
clean:
	$(MAKE) -C "$(KDIR)" M="$(CURDIR)" clean
endif
