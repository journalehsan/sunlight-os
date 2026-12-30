#[cfg(target_os = "sunlightos")]
extern crate sunlight_libc;

use ipp_codec::{decode, encode, ops, tags, Attribute, IppMessage, Value};

fn main() {
    // Independent IPP 2.0 Get-Printer-Attributes wire vector. No socket.
    let wire = b"\x02\0\0\x0b\0\0\0\x07\x01\x47\0\x12attributes-charset\0\x05utf-8\x48\0\x1battributes-natural-language\0\x02en\x45\0\x0bprinter-uri\0\x19ipp://localhost/ipp/print\x03";
    let mut request = IppMessage::new(ops::op::GET_PRINTER_ATTRIBUTES);
    request.request_id = 7;
    for (name, value) in [
        ("attributes-charset", Value::Charset("utf-8".into())),
        (
            "attributes-natural-language",
            Value::NaturalLanguage("en".into()),
        ),
        (
            "printer-uri",
            Value::Uri("ipp://localhost/ipp/print".into()),
        ),
    ] {
        request.push(
            tags::OPERATION,
            Attribute::new(name, value.tag(), vec![value]),
        );
    }
    let bytes = encode(&request).unwrap();
    assert_eq!(bytes, wire);
    assert!(decode(&wire[..wire.len() - 1]).is_err());
    let (mut parsed, offset) = decode(&bytes).unwrap();
    assert_eq!(offset, wire.len());
    assert_eq!(parsed, request);
    parsed.code = ops::status::OK;
    parsed.operation_group().attributes.pop();
    parsed.push(
        tags::PRINTER,
        Attribute::new(
            "printer-name",
            tags::NAME,
            vec![Value::Name("Fixture".into())],
        ),
    );
    let reply = encode(&parsed).unwrap();
    assert_eq!(decode(&reply).unwrap(), (parsed, reply.len()));
    println!("request={} response={:02x?}", offset, reply);
}
