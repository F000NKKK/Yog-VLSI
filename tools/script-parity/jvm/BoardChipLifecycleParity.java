package vlsi.parity;

public final class BoardChipLifecycleParity {
    public static void main(String[] args) {
        var policy = new BoardChipLifecycleScript.BoardChipLifecycle();
        var ids = new String[]{"", "alpha", "Alpha", "α", "😀", "a\0b", "é", "e\u0301", " "};
        long cases = 0;
        for (String current : ids) for (String next : ids) {
            for (boolean installed : new boolean[]{false, true}) {
                for (boolean present : new boolean[]{false, true}) {
                    int expected = !present ? (installed ? 2 : 0)
                            : installed && current.equals(next) ? 0 : 1;
                    int actual = policy.Plan(installed, current, present, new String(next));
                    if (actual != expected) throw new AssertionError("lifecycle decision");
                    cases++;
                }
            }
        }
        System.out.println("BoardChipLifecycle parity: " + cases + " decisions");
    }
}
