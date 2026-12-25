package dev.yog.api;

/** Test-only native boundary. It records the actual generated service frame
 * and returns the chosen authority result. No Minecraft state is touched. */
public final class YogBus {
    public static boolean accept;
    public static int calls;
    public static String label, channel;
    public static int mode;

    public static <R> R call(String address, Object request, Class<R> reply) {
        if (!address.equals("yog-vlsi:script_port_commit") || reply != Boolean.class)
            throw new AssertionError(address);
        try {
            Class<?> type = request.getClass();
            label=(String)type.getMethod("label").invoke(request);
            mode=(Integer)type.getMethod("mode").invoke(request);
            channel=(String)type.getMethod("channel").invoke(request);
        } catch(ReflectiveOperationException error){throw new AssertionError(error);}
        calls++;
        return reply.cast(accept);
    }
}
