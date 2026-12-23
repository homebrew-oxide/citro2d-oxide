// SPDX-License-Identifier: Zlib
//! The vertex shader of citro2d, as PICA200 code.

use alloc::sync::Arc;
use alloc::vec;

use ctru::gpu::Shader;
use ctru::gpu::float::f24;
use ctru::gpu::shbin::{Code, Constant, ConstantType, Output, OutputAttribute, OutputMap, Uniform};

/// Locations of the matrices.
pub const VIEW: i8 = 0;
pub const PROJECTION: i8 = 4;

// Opcodes.
const DP4: u32 = 0x02;
const MUL: u32 = 0x08;
const MOV: u32 = 0x13;
const END: u32 = 0x22;

// Registers. Inputs and outputs have the same numbers.
const POSITION: u32 = 0;
const TEXCOORD0: u32 = 1;
const TEXCOORD1: u32 = 2;
const COLOR: u32 = 3;
const R0: u32 = 0x10;
const R1: u32 = 0x11;
const FLOATS: u32 = 0x20;
/// Holds 0, 1, 0.5 and 1 / 255.
const NUMBERS: u32 = FLOATS + 95;

/// An instruction with one output and up to two inputs. The descriptor is an index into
/// [`DESCRIPTORS`].
const fn encode(opcode: u32, output: u32, inputs: [u32; 2], descriptor: u32) -> u32 {
    opcode << 26 | output << 21 | inputs[0] << 12 | inputs[1] << 7 | descriptor
}

const fn matrix(location: i8, row: u32) -> u32 {
    FLOATS + location as u32 + row
}

const INSTRUCTIONS: [u32; 14] = [
    // r0 = (position, 1)
    encode(MOV, R0, [POSITION, 0], 0),
    encode(MOV, R0, [NUMBERS, 0], 1),
    // r1 = view * r0
    encode(DP4, R1, [matrix(VIEW, 0), R0], 2),
    encode(DP4, R1, [matrix(VIEW, 1), R0], 3),
    encode(DP4, R1, [matrix(VIEW, 2), R0], 4),
    encode(DP4, R1, [matrix(VIEW, 3), R0], 5),
    // position = projection * r1
    encode(DP4, POSITION, [matrix(PROJECTION, 0), R1], 2),
    encode(DP4, POSITION, [matrix(PROJECTION, 1), R1], 3),
    encode(DP4, POSITION, [matrix(PROJECTION, 2), R1], 4),
    encode(DP4, POSITION, [matrix(PROJECTION, 3), R1], 5),
    encode(MOV, TEXCOORD0, [TEXCOORD0, 0], 6),
    encode(MOV, TEXCOORD1, [TEXCOORD1, 0], 6),
    // color = color / 255
    encode(MUL, COLOR, [NUMBERS, COLOR], 7),
    encode(END, 0, [0, 0], 0),
];

// Two bits for each component, with X in the highest ones.
const XYZW: u32 = 0b00_01_10_11;
const YYYY: u32 = 0b01_01_01_01;
const WWWW: u32 = 0b11_11_11_11;

/// Says which components are written, with X in the highest bit, and which component of each
/// input they come from.
const fn descriptor(output: u32, inputs: [u32; 2]) -> u32 {
    output | inputs[0] << 5 | inputs[1] << 14
}

const DESCRIPTORS: [u32; 8] = [
    descriptor(0b1110, [XYZW, 0]),
    descriptor(0b0001, [YYYY, 0]),
    descriptor(0b1000, [XYZW, XYZW]),
    descriptor(0b0100, [XYZW, XYZW]),
    descriptor(0b0010, [XYZW, XYZW]),
    descriptor(0b0001, [XYZW, XYZW]),
    descriptor(0b1111, [XYZW, 0]),
    descriptor(0b1111, [WWWW, XYZW]),
];

pub fn vertex_shader() -> Arc<Shader> {
    let output = |kind: OutputAttribute, register: u32| Output {
        kind: kind as u16,
        register: register as u16,
        mask: 0xF,
    };
    // Inputs come before the float uniforms, which start at 0x10 here.
    let uniform = |name: &str, first: u32, last: u32| Uniform {
        name: name.into(),
        first_register: first as u16,
        last_register: last as u16,
    };
    let matrix = |name, location: i8| {
        let first = 0x10 + location as u32;
        uniform(name, first, first + 3)
    };
    Arc::new(Shader {
        code: Arc::new(Code {
            instructions: INSTRUCTIONS.into(),
            operand_descriptors: DESCRIPTORS.into(),
        }),
        geometry: None,
        merge_outputs: false,
        entry_point: 0,
        end_point: INSTRUCTIONS.len() as u32,
        constants: vec![Constant {
            kind: ConstantType::Float24 as u16,
            id: (NUMBERS - FLOATS) as u16,
            data: [f24(0.0), f24(1.0), f24(0.5), f24(1.0 / 255.0)],
        }],
        outputs: vec![
            output(OutputAttribute::Position, POSITION),
            output(OutputAttribute::TexCoord0, TEXCOORD0),
            output(OutputAttribute::TexCoord1, TEXCOORD1),
            output(OutputAttribute::Color, COLOR),
        ],
        uniforms: vec![
            uniform("iPosition", POSITION, POSITION),
            uniform("iTexCoord", TEXCOORD0, TEXCOORD0),
            uniform("iProcTexCoord", TEXCOORD1, TEXCOORD1),
            uniform("iColor", COLOR, COLOR),
            matrix("mdlvMtx", VIEW),
            matrix("projMtx", PROJECTION),
        ],
        // The meaning of each component, and 0x1F for those without one.
        output_map: OutputMap {
            mask: 0b1111,
            data: [
                4,
                0x0302_0100,
                0x1F1F_0D0C,
                0x1F1F_0F0E,
                0x0B0A_0908,
                0x1F1F_1F1F,
                0x1F1F_1F1F,
                0x1F1F_1F1F,
            ],
            mode: 1,
            clock: 1 << 0 | 1 << 1 | 1 << 8 | 1 << 9,
        },
    })
}
