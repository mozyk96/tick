#!/bin/sh
exec "${TICK_SEED_CC:-cc}" -g0 -s "$@"
