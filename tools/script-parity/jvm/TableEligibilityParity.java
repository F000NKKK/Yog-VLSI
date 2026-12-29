package vlsi.parity;

/** Compare the actual authored classification against the previous rules. */
public final class TableEligibilityParity {
    private static int reason(int code) {
        return switch (code & 255) {
            case 24, 27 -> 1;
            case 12 -> 2;
            case 15, 16, 18, 19 -> 3;
            case 20, 21, 22 -> 4;
            case 10 -> 5;
            default -> 0;
        };
    }

    private static boolean resident(int code) {
        return switch (code & 255) {
            case 18, 19, 20, 21, 22 -> true;
            default -> false;
        };
    }

    public static void main(String[] args) {
        TableEligibilityScript.TableEligibility service = new TableEligibilityScript.TableEligibility();
        long boards = 0;
        long visits = 0;
        int[] reads = {0};
        for (int first = 0; first < 28; first++) {
            for (int second = 0; second < 28; second++) {
                for (int third = 0; third < 28; third++) {
                    int[] codes = {first | 0x7ff00, second | 0x10000, third | 0x300};
                    for (boolean nested : new boolean[]{false, true}) {
                        int expected = nested ? 1 : 0;
                        int expectedReads = 0;
                        if (!nested) {
                            for (int code : codes) {
                                expectedReads++;
                                expected = reason(code);
                                if (expected != 0) break;
                            }
                        }
                        reads[0] = 0;
                        int actual = service.Check(nested, (long) codes.length, i -> {
                            if (i != reads[0]++) throw new AssertionError("classification order");
                            return codes[Math.toIntExact(i)];
                        });
                        if (actual != expected || reads[0] != expectedReads) {
                            throw new AssertionError("classification mismatch");
                        }
                        visits += reads[0];
                        boolean allowed = false;
                        expectedReads = 0;
                        if (!nested) {
                            for (int code : codes) {
                                expectedReads++;
                                allowed = resident(code);
                                if (allowed) break;
                            }
                        }
                        reads[0] = 0;
                        boolean result = service.SupportsInventoryResident(nested, (long) codes.length, i -> {
                            if (i != reads[0]++) throw new AssertionError("resident order");
                            return codes[Math.toIntExact(i)];
                        });
                        if (result != allowed || reads[0] != expectedReads) {
                            throw new AssertionError("resident mismatch");
                        }
                        visits += reads[0];
                        boards++;
                    }
                }
            }
        }
        if (service.Check(false, 0L, i -> { throw new AssertionError("empty"); }) != 0
            || service.SupportsInventoryResident(false, 0L, i -> { throw new AssertionError("empty"); })) {
            throw new AssertionError("empty board");
        }
        System.out.printf("PASS: %d topologies; %d ordered block reads%n", boards, visits);
    }
}
