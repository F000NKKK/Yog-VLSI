"""Canonicalization restricted to independent linker-constructor exports."""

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
