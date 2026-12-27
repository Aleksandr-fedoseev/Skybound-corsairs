#!/bin/bash
# Показ новых героев на отдельном сохранении: run.sh a — Ярош, Рэн, Кая, Мэй; run.sh b — Тарас, Борг, Зара, Мэй; run.sh c — Дрейк, Рэн, Кая, Мэй; run.sh d — Дрейк, Тэсс, Кая, Мэй. Второе слово — этап.
cd "$(dirname "$0")/../.." || exit 1
BEVY_ASSET_ROOT=$PWD/crates/game SKYBOUND_SAVE=$PWD/.studioigor/demo/save_${1:-a}.json SKYBOUND_SCREEN=battle SKYBOUND_STAGE=${2:-3-5} exec ./target/debug/skybound
