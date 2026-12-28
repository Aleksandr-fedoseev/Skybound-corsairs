#!/bin/bash
# Рисует очередь art/2d/poses.tsv в Gemini: готовое пропускает, при лимите меняет аккаунт, упавший браузер поднимает,
# недорисованное повторяет через 20 минут (на ночь) — до 12 проходов. Журнал — art/2d/poses.log.
cd "$(dirname "$0")/../.." || exit 1; L=art/2d/poses.log; A=(0 1 2); n=0
browser() { ss -ltn | grep -q ':9222 ' && return; echo "$(date +%T) браузер: запуск" >> $L
 target/release/webctl start --headless "https://gemini.google.com/u/0/app?hl=en" >/dev/null 2>&1; sleep 6; }
for pass in $(seq 12); do left=0
 while IFS=$'\t' read -r out txt ratio refs; do [ -f "$out" ] && continue
  for try in 1 2 3; do browser
   r=$(GEMINI_RATIO=$ratio GEMINI_USER=${A[$n]} timeout 420 target/release/webctl gemini-image "$out" "$txt" $refs 2>&1 </dev/null); echo "$(date +%T) ${out#art/2d/} u${A[$n]}: ${r:0:200}" >> $L
   [ -f "$out" ] && break
   case "$r" in *ЛИМИТ*|*limit*|*'не дождался за 10'*|*'не открылось'*) n=$(((n+1)%3));;
    *'session not created'*|'') pkill -f 'firefox.*remote-debugging-port 9222'; sleep 3;; esac; sleep 3
  done; [ -f "$out" ] || left=$((left+1))
 done < art/2d/poses.tsv
 [ $left = 0 ] && break; echo "$(date +%T) осталось $left, повтор через 20 минут" >> $L; sleep 1200
done; echo DONE >> $L
