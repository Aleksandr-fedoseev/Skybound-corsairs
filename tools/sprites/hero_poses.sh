#!/bin/bash
# Рисует очередь art/2d/poses.tsv в Gemini: готовое пропускает, при лимите переходит на следующий аккаунт
cd "$(dirname "$0")/../.." || exit 1; L=art/2d/poses.log; A=(0 1 2); n=0
while IFS=$'\t' read -r out txt ratio refs; do [ -f "$out" ] && continue
 for try in 1 2 3 4; do
  r=$(GEMINI_RATIO=$ratio GEMINI_USER=${A[$n]} target/release/webctl gemini-image "$out" "$txt" $refs 2>&1 </dev/null); echo "$(date +%T) ${out#art/2d/} u${A[$n]}: ${r:0:220}" >> $L
  [ -f "$out" ] && break
  case "$r" in *ЛИМИТ*|*limit*|*'не дождался за 10'*|*'не открылось'*) n=$(((n+1)%3));; esac; sleep 3
 done; done < art/2d/poses.tsv; echo DONE >> $L
