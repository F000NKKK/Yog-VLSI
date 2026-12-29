"""Narrow normalization of independent registration trace details."""

def constructor_export_order(lines):
    """Only independent, unique exported providers may be reordered.

    export_mod! registers #[yog_export] entries after content in linker
    constructor order. Retain the exact provider/descriptor pairs and
    every other operation, including the authored Script registration,
    event subscriptions, content, commands and storage registrations.
    """
    provider_names = [line.split("\t")[1] for line in lines if line.startswith("provide\t")]
    assert len(provider_names) == len(set(provider_names)), "duplicate provider"
    start = max(i for i, line in enumerate(lines) if line.startswith("content\t")) + 1
    end = start
    exports = []
    while end < len(lines) and lines[end].startswith("provide\tyog-vlsi:"):
        triple = lines[end:end + 3]
        assert len(triple) == 3
        name = triple[0].split("\t")[1]
        assert triple[1].startswith("call\tyog:bus/declare\t")
        assert triple[2] == f"descriptor\tyog:bus/declare\t{name}"
        exports.append(triple)
        end += 3
    assert exports, "no constructor exports in post-content phase"
    return lines[:start] + [line for triple in sorted(exports) for line in triple] + lines[end:]


def initialization_log_order(lines):
    """Only the exact VLSI initialization log may move after SDK providers.

    Keep both messages, levels, binary frame and every other operation.
    Relocate the initialization frame to the front for comparison; never
    ignore the ready log or another message.
    """
    prefix = "emit\tyog:event/log/record\t"
    indexes = [
        i for i, line in enumerate(lines)
        if line.startswith(prefix)
        and b"[yog-vlsi] initializing VLSI microchip system..." in
            bytes.fromhex(line.removeprefix(prefix))
    ]
    assert len(indexes) == 1, "expected exactly one initialization log"
    index = indexes[0]
    first_content = next(i for i, line in enumerate(lines) if line.startswith("content\t"))
    assert index < first_content, "initialization log must precede content registration"
    return [lines[index]] + lines[:index] + lines[index + 1:]
