`timescale 1ns/1ps

module zphi_karatsuba_mul #(
    parameter int IW = 32,
    parameter int OW = 2 * IW + 2
) (
    input  logic signed [IW-1:0] u0,
    input  logic signed [IW-1:0] u1,
    input  logic signed [IW-1:0] v0,
    input  logic signed [IW-1:0] v1,
    output logic signed [OW-1:0] r0,
    output logic signed [OW-1:0] r1
);
    logic signed [IW:0]     u_sum, v_sum;
    logic signed [2*IW-1:0] p0, p1;
    logic signed [2*IW+1:0] p2;
    logic signed [OW-1:0]   p0_ext, p1_ext;

    assign u_sum = $signed({u0[IW-1], u0}) + $signed({u1[IW-1], u1});
    assign v_sum = $signed({v0[IW-1], v0}) + $signed({v1[IW-1], v1});

    // Exactly 3 integer multipliers for Z[phi] multiplication
    assign p0 = $signed({{IW{u0[IW-1]}}, u0}) * $signed({{IW{v0[IW-1]}}, v0});
    assign p1 = $signed({{IW{u1[IW-1]}}, u1}) * $signed({{IW{v1[IW-1]}}, v1});
    assign p2 = $signed({{(IW+1){u_sum[IW]}}, u_sum}) * $signed({{(IW+1){v_sum[IW]}}, v_sum});

    assign p0_ext = $signed({{2{p0[2*IW-1]}}, p0});
    assign p1_ext = $signed({{2{p1[2*IW-1]}}, p1});

    assign r0 = p0_ext + p1_ext;
    assign r1 = p2 - p0_ext;
endmodule
