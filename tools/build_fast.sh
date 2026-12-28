#!/bin/bash
# Быстрая сборка игры для проверок: ждёт свободную память; журнал ~/.cache/skybound-rec/build.log
mkdir -p ~/.cache/skybound-rec; cd "$(dirname "$0")/.." || exit 1; L=~/.cache/skybound-rec/build.log; : > $L
while pgrep -x rustc >/dev/null || [ "$(awk '/MemAvailable/{print int($2/1024)}' /proc/meminfo)" -lt 2800 ]; do sleep 2; done
nice cargo rustc -j 6 -p game --bin skybound -- -C strip=debuginfo -C opt-level=1 -C debuginfo=0 -C codegen-units=32 >> $L 2>&1; echo "EXIT $?" >> $L
