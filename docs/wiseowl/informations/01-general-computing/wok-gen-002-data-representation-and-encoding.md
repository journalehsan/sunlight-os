# Data Representation and Encoding

- **Document ID:** `WOK-GEN-002`
- **Domain:** General Computing
- **Subdomain:** bits, numbers and text
- **Short description:** Introduces the representations used to store and exchange computing data.
- **Document version:** 1.0
- **Creation date:** 2026-12-26

## Intended knowledge scope

Binary units, integer ranges, floating point, byte order, character encoding and length interpretation.

## Main content

Computers store information as bits grouped into bytes and larger words. Unsigned integers represent a range from zero through a maximum determined by width. Signed representations normally use two’s complement, which makes addition hardware-friendly but requires care with overflow. Floating-point values approximate real numbers using sign, exponent and significand fields; equality and rounding therefore need domain-specific handling.

Text is encoded as bytes. UTF-8 represents Unicode scalar values with one to four bytes and preserves ASCII byte values. A protocol must state whether a length counts bytes, code points, displayed characters or storage units. Multi-byte integers also need a defined byte order. These distinctions explain many boundary bugs: truncating a UTF-8 string by bytes can split a character, and decoding a little-endian field as big-endian changes its value.

## Definitions and terminology

**Bit:** a binary digit. **Byte:** usually eight bits. **Endianness:** byte order of a multi-byte value. **Unicode scalar value:** a Unicode code point excluding surrogate code points. **UTF-8:** a variable-width Unicode encoding. **Overflow:** a result outside the representable range.

## Practical examples

A four-byte little-endian value `01 00 00 00` represents 1. A UTF-8 byte length of 5 may represent fewer than 5 displayed characters. A bounded IPC string should validate UTF-8 and its byte length before copying it.

## Related concepts

Serialization; ABI; checksums; memory layout; internationalization.

## Source references

- Unicode Consortium, *The Unicode Standard*: https://www.unicode.org/versions/latest/
- RFC 3629, UTF-8: https://www.rfc-editor.org/rfc/rfc3629
- IEEE Std 754-2019, floating-point arithmetic.
- Intel SDM: https://www.intel.com/content/www/us/en/developer/articles/technical/intel-sdm.html

## Limitations and uncertainty

Character display width depends on font and shaping, so byte count, character count and screen width are different quantities. Floating-point behavior can vary with format, compiler settings and hardware instructions.
