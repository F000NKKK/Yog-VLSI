package vlsi.parity;

import dev.yog.api.YogBus;
import java.io.DataInputStream;
import java.io.DataOutputStream;
import java.io.EOFException;
import java.lang.reflect.RecordComponent;
import java.net.URL;
import java.net.URLClassLoader;
import java.util.Arrays;

/** Actual generated provider records over a local pipe, not an imitation of JNI. */
public final class ResidentServiceProcess {
    private static final String PROVIDER = "vlsi.parity.ResidentSimulationServiceScript$ResidentSimulationService";

    /** Isolate generated script classes while the actual Yog API remains parent-owned. */
    private static final class Generation extends URLClassLoader {
        Generation() throws Exception {
            super(new URL[]{ResidentServiceProcess.class.getProtectionDomain().getCodeSource().getLocation()});
        }

        @Override protected Class<?> loadClass(String name, boolean resolve) throws ClassNotFoundException {
            if (name.startsWith("vlsi.parity.") && name.contains("Script")) {
                synchronized (getClassLoadingLock(name)) {
                    var existing = findLoadedClass(name);
                    if (existing == null) existing = findClass(name);
                    if (resolve) resolveClass(existing);
                    return existing;
                }
            }
            return super.loadClass(name, resolve);
        }

        byte[] answer(String method, byte[] request) throws Exception {
            Class<?> type = loadClass(PROVIDER);
            Class<?> record = loadClass(PROVIDER + "$" + method + "Request");
            Object value = YogBus.fromBytes(request, record);
            RecordComponent[] fields = record.getRecordComponents();
            Class<?>[] parameterTypes = Arrays.stream(fields).map(RecordComponent::getType).toArray(Class<?>[]::new);
            Object[] args = new Object[fields.length];
            for (int i = 0; i < fields.length; i++) args[i] = fields[i].getAccessor().invoke(value);
            Object result = type.getMethod(method, parameterTypes).invoke(null, args);
            return YogBus.bytes(result);
        }
    }

    public static void main(String[] args) throws Exception {
        var input = new DataInputStream(System.in);
        var output = new DataOutputStream(System.out);
        Generation generation = new Generation();
        try {
            for (;;) {
                int method = input.read();
                if (method == 0 || method == -1) return;
                int length = Integer.reverseBytes(input.readInt());
                byte[] request = input.readNBytes(length);
                if (request.length != length) throw new EOFException("truncated request");
                byte[] reply;
                switch (method) {
                    case 1 -> reply = generation.answer("Open", request);
                    case 2 -> reply = generation.answer("Advance", request);
                    case 3 -> reply = generation.answer("Snapshot", request);
                    case 4 -> reply = generation.answer("Close", request);
                    case 5 -> {
                        generation.close();
                        generation = new Generation();
                        reply = YogBus.bytes(true);
                    }
                    case 6 -> reply = generation.answer("OpenMotion", request);
                    case 7 -> reply = generation.answer("AdvanceMotion", request);
                    case 8 -> reply = generation.answer("SnapshotMotion", request);
                    case 9 -> reply = generation.answer("OpenInventory", request);
                    case 10 -> reply = generation.answer("AdvanceInventory", request);
                    case 11 -> reply = generation.answer("SnapshotInventory", request);
                    case 12 -> reply = generation.answer("OpenNested", request);
                    case 13 -> reply = generation.answer("AdvanceNested", request);
                    case 14 -> reply = generation.answer("SnapshotNested", request);
                    case 15 -> reply = generation.answer("InspectNested", request);
                    default -> throw new IllegalArgumentException("unknown method " + method);
                }
                output.writeInt(Integer.reverseBytes(reply.length));
                output.write(reply);
                output.flush();
            }
        } finally {
            generation.close();
        }
    }
}
