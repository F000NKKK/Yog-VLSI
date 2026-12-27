# Native dropper transition / Нативный переход выбрасывателя

## English

The live Rust component phase now asks the native-target Yog Script record
`DropperTransition.ys` for the pending timer. Only a rising edge starts a new
delay; held or falling power preserves the previously scheduled event. The
host samples its actual neighbors, supplies the existing two-step delay,
retains the block facing and triggered flag, and performs the inventory
transfer at its existing phase. No cell, inventory or saved ABI changes.
The JVM component system retains its equivalent previous formula.

Verification covers all 262,144 combinations of old/new boolean power,
8-bit timers and 8-bit delays, and an actual VM sequence that drops exactly
one item after a short pulse, re-arms, and drops exactly one more item while
the second input remains on. Existing inventory, moving and snapshot
regressions are retained. The source-level fragment and generated record
compile to a single identical x86-64 function on Rust 1.100 -O: no added
call, allocation or measured full-game speedup.

Reproduce after generating the native models:
`bash tools/bench/dropper-transition.sh` (baseline `cae36e6`).

## Русский

Рабочая фаза компонентов Rust использует нативную запись Yog Script
`DropperTransition.ys` для расчёта ожидающего таймера. Только фронт сигнала
назначает новый интервал, удержание и спад сохраняют уже запланированное
событие. Хост по-прежнему читает реальные соседние клетки, использует
прежнюю задержку в два шага, хранит направление и флаг срабатывания и
выполняет перенос предметов в прежней фазе. ABI клетки, инвентаря и
сохранений не меняется. JVM сохраняет эквивалентную формулу.

Проверены 262 144 сочетания мощности, времени и задержки, а также реальная
последовательность VM: короткий импульс переносит один предмет, спад
переустанавливает триггер, следующий фронт переносит ещё один, даже при
длительном удержании мощности. Сохранены прежние тесты инвентарей, движения
и снимков состояния. На Rust 1.100 x86-64 -O обе версии фрагмента
компилируются в одну идентичную функцию. Это не заявление об ускорении
целой игры или FPS.
