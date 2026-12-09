# -*- coding: utf-8 -*-
"""Generate Strings.zh_cn.yres from Strings.yres (English source of truth).

Style: flat string values (like Strings.ru_ru.yres). Formatting codes
(§x) and {placeholders} preserved exactly. Minecraft zh_cn terms:
红石/刻/下界合金/发射器 etc.
"""
import sys
sys.path.insert(0, '.')
from sdat_translate import load, dump

ZH = {
'mod_name': 'Yog VLSI',
'mod_description': '超大规模集成电路——设计并制造红石微芯片，由 Rust 加速的模拟虚拟机运行。含多阶级工作台、ALU 方块与芯片互联。',
'item_group': 'Yog VLSI',
'block.vlsi_workbench': 'VLSI 工作台',
'block.vlsi_workbench.desc': '§7设计并制造红石微芯片。\n§7右键打开设计界面。\n§7放入空白芯片、蓝图或资源。',
'block.alu_wood': '木质 ALU',
'block.alu_wood.desc': '§7放入已编程的微芯片，右键打开节点编辑器。\n§7最大芯片数：2 | 每面数字通道数：8',
'block.alu_stone': '石质 ALU',
'block.alu_stone.desc': '§7放入已编程的微芯片，右键打开节点编辑器。\n§7最大芯片数：3 | 每面数字通道数：16',
'block.alu_gold': '金质 ALU',
'block.alu_gold.desc': '§7放入已编程的微芯片，右键打开节点编辑器。\n§7最大芯片数：4 | 每面数字通道数：24',
'block.alu_iron': '铁质 ALU',
'block.alu_iron.desc': '§7放入已编程的微芯片，右键打开节点编辑器。\n§7最大芯片数：5 | 每面数字通道数：32',
'block.alu_diamond': '钻石 ALU',
'block.alu_diamond.desc': '§7放入已编程的微芯片，右键打开节点编辑器。\n§7最大芯片数：6 | 每面数字通道数：48',
'block.alu_netherite': '下界合金 ALU',
'block.alu_netherite.desc': '§7放入已编程的微芯片，右键打开节点编辑器。\n§7最大芯片数：8 | 每面数字通道数：64',
'block.analog_cable': '模拟线缆',
'block.analog_cable.desc': '§7传输单路模拟红石信号（0–15）。\n§7将红石端口接到外部红石线路。',
'block.digital_cable': '数字线缆',
'block.digital_cable.desc': '§7最多传输 256 位数字信号（64 通道 × 4 色）。\n§7在 ALU 之间连接数字端口。',
'block.redstone_port': '红石端口',
'block.redstone_port.desc': '§7将模拟线缆接入红石。\n§7右键命名并设置输入或输出；名称会显示在 ALU 界面上。',
'block.port_input': 'VLSI 端口（输入）',
'block.port_output': 'VLSI 端口（输出）',
'block.port_bidi': 'VLSI 端口（双向）',
'block.port.desc': '§7放置在芯片的虚拟电路内。\n§7右键命名并设置输入/输出/双向。',
'chip.info': '§7{tier} · §b每刻最多 {steps} 步',
'chip.ports': '§7端口：{ports}',
'chip.no_ports': '§7端口：无',
'item.chip_wood': '木质微芯片',
'item.chip_wood.desc': '§7阶级：§e木质§7 | §b8 步/刻§7 | §a16×16 世界\n§7放入§6VLSI 工作台§7设计电路。\n§7端口：无（未编程）',
'item.chip_stone': '石质微芯片',
'item.chip_stone.desc': '§7阶级：§e石质§7 | §b32 步/刻§7 | §a32×32 世界\n§7放入§6VLSI 工作台§7设计电路。\n§7端口：无（未编程）',
'item.chip_gold': '金质微芯片',
'item.chip_gold.desc': '§7阶级：§e金质§7 | §b128 步/刻§7 | §a64×64 世界\n§7放入§6VLSI 工作台§7设计电路。\n§7端口：无（未编程）',
'item.chip_iron': '铁质微芯片',
'item.chip_iron.desc': '§7阶级：§e铁质§7 | §b512 步/刻§7 | §a64×64 世界\n§7放入§6VLSI 工作台§7设计电路。\n§7端口：无（未编程）',
'item.chip_diamond': '钻石微芯片',
'item.chip_diamond.desc': '§7阶级：§e钻石§7 | §b4096 步/刻§7 | §a128×128 世界\n§7放入§6VLSI 工作台§7设计电路。\n§7端口：无（未编程）',
'item.chip_netherite': '下界合金微芯片',
'item.chip_netherite.desc': '§7阶级：§e下界合金§7 | §b32768 步/刻§7 | §a256×256 世界\n§7放入§6VLSI 工作台§7设计电路。\n§7端口：无（未编程）',
'item.blueprint': 'VLSI 蓝图',
'item.blueprint.desc': '§7保存芯片设计，便于分享。\n§7放入 VLSI 工作台即可导入。\n§7先合成空白蓝图，再从工作台导出。',
'resource_redstone': '红石',
'resource_iron': '铁',
'resource_gold': '金',
'resource_quartz': '石英',
'resource_wood': '木材',
'resource_stone': '石头',
'tier_wood': '木质',
'tier_stone': '石质',
'tier_gold': '金质',
'tier_iron': '铁质',
'tier_diamond': '钻石',
'tier_netherite': '下界合金',
'port_mode_input': '输入',
'port_mode_output': '输出',
'port_mode_bidi': '双向',
'port_short_input': '入',
'port_short_output': '出',
'port_short_bidi': '双向',
'screen.workbench.title': 'VLSI 工作台',
'screen.workbench.chip': '芯片',
'screen.workbench.resources': '资源',
'screen.workbench.edit': '设计',
'screen.workbench.fabricate': '制造',
'screen.port.title': '端口',
'screen.port.channel_placeholder': '总线通道（位于数字线缆上）',
'screen.port.name_placeholder': '引脚名称',
'screen.port.done': '完成',
'screen.alu.chips': '芯片',
'screen.alu.clear_links': '清除连线',
'screen.workbench.blueprint': '蓝图',
'screen.workbench.blueprint_help': '把蓝图放进这里。\n空白蓝图：命名，选阶级和起始内容（空白或现成门电路），然后创建。\n已写入的蓝图：在编辑器中打开，或用它制造芯片。',
'screen.workbench.no_blueprint': '没有蓝图',
'screen.workbench.name': '名称',
'screen.workbench.name_placeholder': '设计名称…',
'screen.workbench.tier': '阶级：{tier}',
'screen.workbench.template': '起始：{template}',
'screen.workbench.template_empty': '空白',
'screen.workbench.create': '创建',
'screen.workbench.design_tier': '{tier} · {ports} 个端口 · {blocks} 个方块',
'screen.workbench.cost': '造价',
'screen.workbench.cost_row': '{resource}：需 {need}（存 {have}）',
'screen.workbench.free': '免费——空白设计',
'screen.workbench.resource_tooltip': '{resource}：{amount}\n可放入：{inputs}',
'screen.alu.title': '{tier} ALU——{chips}/{max} 个芯片运行中',
'screen.alu.slots': '此阶级下 1–{max} 号槽位有效',
'screen.alu.inputs': '输入',
'screen.alu.outputs': '输出',
'screen.alu.sleeping': '停机',
'screen.alu.empty': '把已编程的芯片放入下方槽位',
'screen.alu.bus': '总线 {side}',
'screen.alu.help': '输入（左）：各面线缆送进来的信号。输出（右）：送出到该面线缆的信号。\n从输出引脚（右缘）拖到输入引脚（左缘）即可连线——芯片到芯片的连线留在 ALU 内部。\n把连线从输入引脚拖走可移动它，拖到空白处则删除。按标题拖动芯片或输入/输出面板。\n拖动空白处移动视图，滚轮缩放。\n数字线缆接到的一侧是总线：连入通道左引脚即可驱动它，从右引脚接出即可读取；拉下其底部横条可增加通道。\n给红石端口命名（右键它），名称会显示在其线缆所接的一侧。',
'screen.port.redstone_title': '红石端口',
'block.display': '显示器',
'block.display.desc': '§7带 GPU 的 256×256 屏幕，通过数字线缆驱动。\n§7画面显示在放置时朝向你的那一面。\n§7右键设置尺寸（1–1024 格）和总线通道。',
'screen.display.title': '显示器',
'screen.display.size_placeholder': '尺寸（格，1–1024）',
'screen.display.channel_placeholder': '起始总线通道',
'screen.display.channels': '通道 {first}–{last}：数据 8、寄存器 8、切换、应答',
'display.no_room': '这里放不下 {size}×{size} 的屏幕',
'command.help': '§6Yog VLSI §7——超大规模集成电路\n§7设计保存在蓝图上：把蓝图放进 VLSI 工作台。\n§7/vlsi save                 §f——保存正在编辑的电路并返回\n§7/vlsi info                 §f——显示手持芯片的信息',
'command.no_nbt': '§c手持物品没有 NBT。',
'command.no_chip': '§c没有 VLSI 芯片数据。',
'command.no_ports': '§7（无）',
'command.port': '  §e{label}§7：{mode}（{x}，{y}，{z}）',
'command.chip': '§6芯片：§f{name}\n§7ID：§f{id}\n§7阶级：§e{tier}\n§7端口：\n{ports}',
'editor.no_dimension': '§c无法进入编辑器维度——详见游戏日志。',
'editor.editing': '§6正在编辑“{name}”——{tier} 阶，{width}×{depth}。§7完成后输入 /vlsi save。',
'editor.not_editing': '§c你当前没有在编辑 VLSI 电路。',
'editor.summary': '{ports} 个端口，{blocks} 个方块',
'editor.saved': '§a已将“{name}”保存到其蓝图——{summary}。',
'editor.saved_new': '§a已将“{name}”保存到物品栏中的新蓝图——{summary}。',
'editor.saved_dropped': '§e已将“{name}”保存到落在此处的新蓝图——{summary}。',
'editor.workbench_only': '§c电路编辑器只能从 VLSI 工作台进入。',
'board.wire_direction': '§c连线必须从输出引脚连到输入引脚。',
'workbench.need_blank': '§c请把空白蓝图放入工作台。',
'workbench.no_design': '§c没有名为“{design}”的设计。',
'workbench.write_failed': '§c无法写入蓝图。',
'workbench.created': '§a已创建“{name}”（{tier} 阶）。',
'workbench.need_written': '§c请把已写入的蓝图放入工作台。',
'workbench.take_chip': '§c请先取出芯片槽中的芯片。',
'workbench.not_enough': '§c资源不足：{missing}。',
'workbench.chip_failed': '§c无法把芯片放入芯片槽。',
'workbench.fabricated': '§a已制造“{name}”（{tier} 阶，{ports} 个端口）。',
}

en = load('D:/Yog-VLSI/resources/Strings.yres')
en_keys = [k for k in en.keys()]
assert set(en_keys) == set(ZH), (
    'key mismatch: missing=' + str(set(en_keys) - set(ZH)) +
    ' extra=' + str(set(ZH) - set(en_keys)))

# sanity: keep every {placeholder} and §-code sequence of the source
import re
bad = []
for k in en_keys:
    src = en[k]['value'] if isinstance(en[k], dict) else en[k]
    want_ph = sorted(re.findall(r'\{[a-z_]+\}', src))
    got_ph = sorted(re.findall(r'\{[a-z_]+\}', ZH[k]))
    if want_ph != got_ph:
        bad.append((k, 'placeholders', want_ph, got_ph))
    want_codes = re.findall(r'§.', src)
    got_codes = re.findall(r'§.', ZH[k])
    if want_codes != got_codes:
        bad.append((k, 'codes', want_codes, got_codes))
    for ch in ['\n']:
        if src.count(ch) != ZH[k].count(ch):
            bad.append((k, 'newlines', src.count(ch), ZH[k].count(ch)))
for b in bad:
    print('MISMATCH', b)
if bad:
    sys.exit(1)

dump(ZH, 'D:/Yog-VLSI/resources/Strings.zh_cn.yres')
print('written Strings.zh_cn.yres')

# verify by decoding with our (format-faithful) reader
back = load('D:/Yog-VLSI/resources/Strings.zh_cn.yres')
assert back == ZH, 'decode mismatch'
print('decode verification OK: 127 keys round-trip')
