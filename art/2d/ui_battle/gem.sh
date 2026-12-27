#!/bin/bash
# Рисунки интерфейса по jobs.tsv: готовые пропускает, при лимите меняет аккаунт; ждёт, пока освободится браузер
cd "$(dirname "$0")/../../.." || exit 1; D=art/2d/ui_battle; L=$D/gem.log; A=(0 2 1); n=0; u=${A[0]}
while systemctl --user is-active -q sky-img || systemctl --user is-active -q sky-fix; do sleep 3; done
while IFS=$'\t' read -r out txt ratio refs; do [ -f $D/$out ] && continue
 for try in 1 2 3 4; do
  r=$(GEMINI_RATIO=$ratio GEMINI_USER=$u target/release/webctl gemini-image $D/$out $D/$txt $refs 2>&1 </dev/null); echo "$(date +%T) $out u$u: ${r:0:300}" >> $L
  [ -f $D/$out ] && break
  case "$r" in *ЛИМИТ*|*limit*|*'не дождался за 10'*) n=$(((n+1)%3)); u=${A[$n]};; esac; sleep 3
 done; done < $D/jobs.tsv; echo DONE >> $L
