package dev.yog.api;

import java.nio.file.*;
import java.util.*;
import java.lang.reflect.Method;
import java.util.function.Function;
import dev.yog.data.YogFrame;
import dev.yog.script.yog.Text;
import yogscript.yog_vlsi.ItemTooltipsScript.ItemTooltips;
import yogscript.yog_vlsi.BlueprintTextDataScript.BlueprintTextData;
import yogscript.yog_vlsi.ChipTextDataScript.ChipTextData;
import yogscript.yog_vlsi.ChipPortTextDataScript.ChipPortTextData;

public class TooltipProbe {
    static final YogExportRecord PORT = new YogExportRecord(ChipPortTextData.class, YogExportScalar.STRING,
            YogExportScalar.BOOL, YogExportScalar.BOOL);
    static final YogExportOptional CHIP = new YogExportOptional(new YogExportRecord(ChipTextData.class,
            YogExportScalar.STRING, YogExportScalar.STRING, YogExportScalar.U32,
            new YogExportArray(ChipPortTextData.class, PORT)));
    static final YogExportOptional BP = new YogExportOptional(new YogExportRecord(BlueprintTextData.class,
            YogExportScalar.STRING, YogExportScalar.STRING, YogExportScalar.U64, YogExportScalar.U64));
    static final YogExportArray ITEMS = new YogExportArray(String.class, YogExportScalar.STRING);
    record Pattern(String raw, String compiled) {}
    static String decode(String x) { return new String(Base64.getDecoder().decode(x), java.nio.charset.StandardCharsets.UTF_8); }
    static Object wire(Map<String,String> frames,String which,YogExportType type) {
        return YogExportCalls.readReply(new YogFrame.Unpacker(HexFormat.of().parseHex(frames.get(which))),type);
    }
    static void same(Object a,Object b) { if (!Objects.equals(a,b)) throw new AssertionError(a+" != "+b); }
    static String text(Method resolve, Text t, Map<String,Pattern> locale) throws Exception {
        return (String) resolve.invoke(t,(Function<String,String>)key->locale.get(key).compiled());
    }
    static String raw(Map<String,Pattern> locale,String key) { return locale.get("yog-vlsi."+key).raw(); }
    public static void main(String[] args) throws Exception {
        Map<String,String> frames=new HashMap<>();
        for(String line:Files.readAllLines(Path.of(args[0]))) if(line.startsWith("TOOLTIP ")) {
            String[] p=line.split(" ",3); frames.put(p[1],p[2]);
        }
        Map<String,Map<String,Pattern>> locales=new LinkedHashMap<>();
        for(String line:Files.readAllLines(Path.of(args[1]))) {
            String[] p=line.split("\t");
            locales.computeIfAbsent(p[0],k->new HashMap<>()).put(p[1],new Pattern(decode(p[2]),decode(p[3])));
        }
        String[] tiers={"wood","stone","gold","iron","diamond","netherite"};
        String[] items=(String[])wire(frames,"items",ITEMS);
        same(items.length,tiers.length);
        for(int i=0;i<tiers.length;i++)same(items[i],"yog-vlsi:chip_"+tiers[i]);
        same(wire(frames,"blank-blueprint",BP),null);
        same(wire(frames,"blank-chip",CHIP),null);
        Method resolve=Text.class.getDeclaredMethod("resolve",Function.class);
        resolve.setAccessible(true);
        int n=0;
        for(String tier:tiers) {
            var bp=(BlueprintTextData)wire(frames,"blueprint-"+tier,BP);
            var chip=(ChipTextData)wire(frames,"chip-"+tier,CHIP);
            var empty=(ChipTextData)wire(frames,"empty-"+tier,CHIP);
            same(bp.Name(),"Схема");same(chip.Name(),"Чип");same(bp.Ports(),3L);same(bp.Blocks(),0L);
            same(bp.Tier(),"yog-vlsi.tier_"+tier);same(chip.Tier(),bp.Tier());same(chip.Ports().length,3);same(empty.Ports().length,0);
            for(var locale:locales.values()) {
                // In the non-game fixture native translation has no host. Supply
                // the same real localized tier value the live native codec returns.
                String localized=raw(locale,"tier_"+tier);
                var b=new BlueprintTextData(bp.Name(),localized,bp.Ports(),bp.Blocks());
                var c=new ChipTextData(chip.Name(),localized,chip.Steps(),chip.Ports());
                same("§7"+text(resolve,ItemTooltips.BlueprintLine(b),locale),"§7"+raw(locale,"screen.workbench.design_tier").replace("{tier}",localized).replace("{ports}","3").replace("{blocks}","0"));
                same(text(resolve,ItemTooltips.ChipLine(c),locale),raw(locale,"chip.info").replace("{tier}",localized).replace("{steps}",Long.toString(chip.Steps())));
                same(text(resolve,ItemTooltips.PortLine(chip.Ports()),locale),raw(locale,"chip.ports").replace("{ports}","→A, B→, ↔В"));
                same(text(resolve,ItemTooltips.PortLine(empty.Ports()),locale),raw(locale,"chip.no_ports"));
                n+=4;
            }
        }
        System.out.println("PASS "+frames.size()+" native frames, "+n+" localized lines");
    }
}
