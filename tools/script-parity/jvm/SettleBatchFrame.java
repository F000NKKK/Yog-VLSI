package vlsi.parity;

import dev.yog.api.YogBus;
import java.nio.file.Files;
import java.nio.file.Path;
import vlsi.parity.RedstoneSimulationServiceScript.RedstoneSimulationService;

public final class SettleBatchFrame {
    public static void main(String[] args) throws Exception {
        var request = YogBus.fromBytes(Files.readAllBytes(Path.of(args[0])),
            RedstoneSimulationService.SimulateRequest.class);
        if (request.size() != 8 || request.budget() != 32 || request.hasTicked())
            throw new AssertionError("request metadata");
        int[] reply = RedstoneSimulationService.Simulate(request.size(), request.indices(),
            request.state(), request.hasTicked(), request.budget());
        if (reply.length != request.state().length + 2)
            throw new AssertionError("service reply length");
        Files.write(Path.of(args[1]), YogBus.bytes(reply));
        System.out.println("Actual generated JVM typed settle request/reply frames passed");
    }
}
