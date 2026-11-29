#!/usr/bin/env bash
# Очередь роликов бойцов через webctl gemini-video (Firefox: target/release/webctl start).
#   tools/sprites/video_queue.sh [пауза_при_отказе_мин]  — лог в stdout: ГОТОВ / ЖДУ / ОШИБКА / ВСЁ
# Готовым считается ролик новее заготовки ref.png. Отказ Gemini (нагрузка, лимит) — ждём и повторяем.
cd "$(dirname "$0")/../.." || exit 1
WAIT_MIN=${1:-15}
W=target/release/webctl

QUEUE=(
  storm_ray:idle storm_ray:attack storm_ray:hit
  ren:idle ren:attack ren:hit
  mei:idle mei:attack mei:hit
  kaya:hit
  imperial_marine:idle imperial_marine:attack imperial_marine:hit
  imperial_gunner:idle imperial_gunner:attack imperial_gunner:hit
  kaya:skill borg:skill ren:skill mei:skill
  kaya:ult borg:ult ren:ult mei:ult
  kaya:death borg:death ren:death mei:death
  kaya:victory borg:victory ren:victory mei:victory
)

errors=0
for item in "${QUEUE[@]}"; do
  unit=${item%%:*} clip=${item#*:}
  dir=art/2d/$unit/video
  [[ $dir/$clip.mp4 -nt $dir/ref.png ]] && continue
  while true; do
    out=$($W gemini-video "$unit" "$clip" 2>&1 | tail -1)
    if [[ $out == *.mp4* ]]; then
      echo "$(date +%H:%M) ГОТОВ $unit $clip — $out"
      errors=0
      sleep 60
      break
    elif [[ $out == *ОТКАЗ* || $out == *ЛИМИТ* ]]; then
      echo "$(date +%H:%M) ЖДУ $unit $clip — ${out:0:90}"
      errors=0  # стоп — только на ошибках подряд, без ожидания лимита между ними
    else
      errors=$((errors + 1))
      echo "$(date +%H:%M) ОШИБКА $unit $clip — $out"
      ((errors >= 3)) && { echo "$(date +%H:%M) СТОП: три ошибки подряд"; exit 1; }
    fi
    sleep $((WAIT_MIN * 60))
  done
done
echo "$(date +%H:%M) ВСЁ: очередь пройдена"
