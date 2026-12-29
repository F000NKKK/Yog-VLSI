package vlsi.parity;

/** Production packed face encoding compared to the historical nibble frame. */
public final class NestedFaceEncodingParity {
    private static void verify(int[] levels) {
        int expected=0;
        for(int i=0;i<levels.length;i++) expected|=Math.min(levels[i],15)<<(4*i);
        var frame=new NestedFaceLevelsScript.NestedFaceLevels(levels[0],levels[1],levels[2],levels[3],levels[4],levels[5]);
        if(frame.Encode()!=expected) throw new AssertionError("packed face mismatch");
    }

    public static void main(String[] args) {
        for(int face=0;face<6;face++) for(int level=0;level<256;level++) {
            int[] levels={1,2,3,4,5,6}; levels[face]=level; verify(levels);
        }
        int random=0x9e3779b9;
        for(int i=0;i<65536;i++) {
            int[] levels=new int[6];
            for(int face=0;face<6;face++) {
                random=random*1664525+1013904223; levels[face]=random>>>24;
            }
            verify(levels);
        }
        System.out.println("PASS: 67072 actual JVM face frames, including every byte in each physical face");
    }
}
