package dev.yog.api;

/** Controlled test-only native boundary: never edits Minecraft state. */
public final class YogBus {
    public static boolean accept;
    public static int calls, size, channel;

    public static <R> R call(String address, Object request, Class<R> reply) {
        if (!address.equals("yog-vlsi:script_display_commit") || reply != Boolean.class)
            throw new AssertionError(address);
        try {
            Class<?> type = request.getClass();
            size = (Integer) type.getMethod("size").invoke(request);
            channel = (Integer) type.getMethod("channel").invoke(request);
        } catch (ReflectiveOperationException error) {
            throw new AssertionError(error);
        }
        calls++;
        return reply.cast(accept);
    }
}
