# Aerox 3 Wireless Gen 2 onboard lighting

Clicking **Send** in Device Center's **Lighting** panel checks the program, applies the selected colours or
animation and saves lighting alone on the mouse. The app then releases any live override so the saved program
can run. The CLI's `--lights` changes only the live override. Saving the lighting record while an override is
active does not copy that override into the record.

## Evidence and scope

On 2026-12-28, an owner saved **Off** for all three zones on an Aerox 3 Wireless Gen 2 through its
2.4 GHz receiver (`1038:1890`). After quitting Device Center, switching the mouse off and on and reconnecting
to the receiver, all three zones stayed off. This verifies persistence for that choice over the receiver.
Persistence over USB cable (`1038:1892`), individual colours and Rainbow still need hardware tests.

The protocol reference is the SteelSeries GG Engine firmware set 1.1.5 for the mouse
(`firmware-aerox-3-wireless-gen2-mouse-1.1.5.padded_bin`) and the Nordic receiver
(`firmware-aerox-3-wireless-gen2-nordic-dongle-1.1.5.padded_bin`). The relevant parts are the
lighting program handlers for 20/A0, the lighting object selected by 11 02, the startup load and
the receiver's command forwarding and lighting mirror. The [published GG device description](https://github.com/OpenMouse-Project/mouse-protocol/blob/a83006e23eaefc21c0abdbcbaaff031ecf49bd90/src/steelseries/aerox-3-wireless-gen2.ts#L22-L29)
also identifies the two USB products, report size and receiver routing bit. It does not describe this program layout.

In offline tests with simulated flash and radio I/O, three different colours, all black and the original
animation each survived simulated startup. Active and idle brightness, timers, button assignments and sensitivity
were unchanged. The lighting operation sends no version query, factory reset or general settings save.

## Reports

Report ID zero precedes each 64-byte payload. Numbers below are hexadecimal. Pad unused output bytes with zero.

| Operation | Cable (1892) | Receiver to mouse (1890) | Expected reply |
|---|---|---|---|
| Read layout | `A0 20 74 00` | `E0 20 74 00` | Echo and 32 bytes |
| Read three records and mode | `A0 38 94 00` | `E0 38 94 00` | Echo and 56 bytes |
| Stage exactly that region | `20 38 94 00` and 56 bytes | `60 38 94 00` and 56 bytes | Echo and zero |
| Commit lighting only | `11 02` | `51 02` | Echo and zero |
| Release live override | `22 FF` | `62 FF` | Echo and zero |

On 1890, A0 reads the receiver's own copy. The receiver forwards 60 and 51, then mirrors the changes.
Check both programs before writing, before committing and after the commit. Read replies do not echo
the offset or length. Reject unknown layouts, incomplete reports, missing receipts and nonzero status.
The final read checks the active program. Only a restart can verify flash.

## Layout

The 32 bytes at 74 contain a little-endian count of three, three eight-byte entries and another count of
three. The entries have indices 0, 1 and 2 with selectors 1, FF and FF. All their other bytes are zero.
At 94 each of the three 16-byte records has eight FF bytes, three RGB bytes, its zero-based zone number
and four zero bytes. At C4 an eight-byte little-endian value of one enables the existing animation,
zero selects static colours. Only these RGB bytes and the mode can change. An all-black static program
is Off. For a single-zone change, require an existing static program so no other zone loses an animation.
To restore the factory rainbow configuration, set the RGB fields to zero and the mode to one. No palette,
effect instructions, brightness or power settings are overwritten.
