"""Fixtures ONNX deterministas del adaptador onnx-runtime (P062), sin
dependencias externas: protobuf empaquetado a mano igual que el fixture del
cuantizador (P093). Tres modelos: válido (MatMul F32), inválido (magic
corrupto) y custom op (nodo con dominio no registrado)."""

import struct


def _varint(value):
    out = bytearray()
    while True:
        byte = value & 0x7F
        value >>= 7
        if value:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            return bytes(out)


def _tag(field, wire):
    return _varint((field << 3) | wire)


def _string_field(field, text):
    raw = text.encode()
    return _tag(field, 2) + _varint(len(raw)) + raw


def _message_field(field, raw):
    return _tag(field, 2) + _varint(len(raw)) + raw


def _value_info(name, dims):
    # type(2){ tensor_type(1){ elem_type(1)=FLOAT, shape(2){ dim(1){ dim_value(1) }... } } }
    shape = b"".join(_message_field(1, _tag(1, 0) + _varint(dim)) for dim in dims)
    tensor = _tag(1, 0) + _varint(1) + _message_field(2, shape)
    type_proto = _message_field(1, tensor)
    return _string_field(1, name) + _message_field(2, type_proto)


def valid_matmul_fixture():
    """y = x · W (MatMul F32 [1x64 · 64x128]) — modelo seguro de sonda."""
    W = struct.pack("<8192f", *(1.0 + (index % 97) * 0.031 for index in range(64 * 128)))
    weight = (_tag(1, 0) + _varint(64)
              + _tag(1, 0) + _varint(128)
              + _tag(2, 0) + _varint(1)
              + _tag(8, 2) + _varint(1) + b"w"
              + _tag(9, 2) + _varint(len(W)) + W)
    graph = (_string_field(2, "onnxrt-probe")
             + _message_field(5, weight)
             + _message_field(11, _value_info("x", [1, 64]))
             + _message_field(12, _value_info("y", [1, 128]))
             + _message_field(1, (_string_field(4, "MatMul")
                                  + _string_field(1, "x") + _string_field(1, "w")
                                  + _string_field(2, "y")
                                  + _string_field(3, "onnxrt-node")))
             + _string_field(2, "larm-onnxrt-fixture"))
    return (_tag(1, 0) + _varint(8)
            + _message_field(7, graph)
            + _message_field(8, (_string_field(1, "") + _tag(2, 0) + _varint(17)))
            + _message_field(14, (_string_field(1, "")
                                  + _tag(2, 0) + _varint(17))))


def invalid_fixture():
    """Magic corrupto: el lector de ORT debe rechazarlo (oráculo invalid ONNX)."""
    return b"NOGG" + valid_matmul_fixture()[4:]


def custom_op_fixture():
    """Nodo MatMul con dominio no registrado (`com.larm.custom`): la sesión
    debe rechazarlo por custom op no aprobado (oráculo custom op rejected)."""
    W = struct.pack("<8192f", *(1.0 for _ in range(64 * 128)))
    weight = (_tag(1, 0) + _varint(64)
              + _tag(1, 0) + _varint(128)
              + _tag(2, 0) + _varint(1)
              + _tag(8, 2) + _varint(1) + b"w"
              + _tag(9, 2) + _varint(len(W)) + W)
    graph = (_string_field(2, "onnxrt-custom")
             + _message_field(5, weight)
             + _message_field(11, _value_info("x", [1, 64]))
             + _message_field(12, _value_info("y", [1, 128]))
             + _message_field(1, (_string_field(4, "MatMul")
                                  + _string_field(1, "x") + _string_field(1, "w")
                                  + _string_field(2, "y")
                                  + _string_field(3, "onnxrt-custom-node")
                                  + _string_field(7, "com.larm.custom")))
             + _string_field(2, "larm-onnxrt-custom"))
    return (_tag(1, 0) + _varint(8)
            + _message_field(7, graph)
            + _message_field(8, (_string_field(1, "") + _tag(2, 0) + _varint(17)))
            + _message_field(14, (_string_field(1, "")
                                  + _tag(2, 0) + _varint(17))))
