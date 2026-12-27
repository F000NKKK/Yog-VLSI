# Native wire shape / Нативная форма провода

The host still samples actual neighboring cells, component orientation, and
ascending or descending wire links. The native-target Yog Script record
`WireShape.ys` owns the four-bit horizontal mask normalization. A dot
powers every horizontal direction, a single-axis connection powers both
directions of that axis, and mixed axes preserve the sampled turns. Down
is always set; Up is never set. No wire topology, power propagation, phase
ordering, saved layout, or public host interface changes.

The independent JVM electrical phase keeps its original equivalent formula.
Verification is not a game-FPS claim: all 16 masks, 512 actual VM terrain
layouts (including blocked upward links), and 16 component orientations
match the historical native formula. The same record also compiles and
executes on the JVM over all 16 masks. The existing independent electrical
fixture runner, emitted by the current source Java compiler and executed on
JDK 21, matched 2,576 native cell-state cases and 92 native electrical
snapshots (582,406 active cells, 269,141 wire levels, 71 topology changes).

Local AMD EPYC 9V45 / Rust 1.100 -O: four alternating-order runs of the
actual old and new mask-gathering/normalization fragments measured
2.385–2.650 ns versus 1.352–1.415 ns per call (about 42–47% lower elapsed
time). Neighbor sampling is represented by precomputed flags in this
microbenchmark; it does not measure a complete wire pass or Minecraft FPS.
Reproduce after `yog check` with `bash tools/bench/wire-shape.sh` (baseline
`0e3eda0`).

## Русский

Хост по-прежнему читает реальные соседние клетки и направление компонентов,
а также связи провода вверх и вниз по ступеням. Нативная запись Yog Script
`WireShape.ys` определяет форму из четырёхбитной маски горизонтальных
соединений. Изолированная точка питает все четыре стороны, одна ось
сохраняет прямую линию в обе стороны; при смешанных осях сохраняются
исходные соединения. Нижнее направление всегда включено, верхнее нет.
Топология, распространение сигнала, порядок фаз и формат сохранений не
изменены.

Независимая JVM-фаза сохраняет прежнюю эквивалентную формулу. Проверены
все 16 масок, 512 реальных конфигураций геометрии VM и 16 ориентаций
компонентов. Та же запись скомпилирована и выполнена на JVM для всех
16 масок. Независимая JVM-фаза на JDK 21 совпала с реальной нативной VM
на 2 576 состояниях клеток и 92 электрических снимках (582 406
активных клеток, 269 141 уровней провода, 71 изменение топологии).
Локальный изолированный замер AMD EPYC 9V45/Rust 1.100 -O:
2,385–2,650 нс против 1,352–1,415 нс (на 42–47% меньше времени).
В этом замере соседние сигналы заранее вычислены; это не измерение всей VM
или FPS игры. Повторить после `yog check`: `bash tools/bench/wire-shape.sh`.
