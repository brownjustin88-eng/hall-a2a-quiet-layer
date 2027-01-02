`timescale 1ns/1ps

// Explicit W x W -> 2W signed multiplier wrapper so Yosys synthesizes exact 32x32 multipliers
// (matching Karatsuba's 32x32 input widths instead of expanding 64x64 Booth arrays!).
module signed_mul_narrow #(
    parameter int W = 32
) (
    input  logic signed [W-1:0]   u,
    input  logic signed [W-1:0]   v,
    output logic signed [2*W-1:0] p
);
    assign p = u * v;
endmodule

module biquad_naive_alu #(
    parameter int W  = 32,
    parameter int OW = 2 * W + 5
) (
    input  logic                 clk,
    input  logic                 rst,
    input  logic                 valid_in,
    input  logic signed [W-1:0]  xa, xb, xc, xd,
    input  logic signed [W-1:0]  ya, yb, yc, yd,
    output logic                 valid_out,
    output logic signed [OW-1:0] za, zb, zc, zd
);
    // 16 explicit W x W -> 2W signed multipliers (apples-to-apples vs 9-mul Karatsuba!)
    logic signed [2*W-1:0] p_aa, p_bb, p_cc, p_dd;
    logic signed [2*W-1:0] p_ab, p_ba, p_cd, p_dc;
    logic signed [2*W-1:0] p_ac, p_ca, p_bd, p_db;
    logic signed [2*W-1:0] p_ad, p_da, p_bc, p_cb;

    signed_mul_narrow #(.W(W)) m00 (.u(xa), .v(ya), .p(p_aa));
    signed_mul_narrow #(.W(W)) m01 (.u(xb), .v(yb), .p(p_bb));
    signed_mul_narrow #(.W(W)) m02 (.u(xc), .v(yc), .p(p_cc));
    signed_mul_narrow #(.W(W)) m03 (.u(xd), .v(yd), .p(p_dd));
    signed_mul_narrow #(.W(W)) m04 (.u(xa), .v(yb), .p(p_ab));
    signed_mul_narrow #(.W(W)) m05 (.u(xb), .v(ya), .p(p_ba));
    signed_mul_narrow #(.W(W)) m06 (.u(xc), .v(yd), .p(p_cd));
    signed_mul_narrow #(.W(W)) m07 (.u(xd), .v(yc), .p(p_dc));
    signed_mul_narrow #(.W(W)) m08 (.u(xa), .v(yc), .p(p_ac));
    signed_mul_narrow #(.W(W)) m09 (.u(xc), .v(ya), .p(p_ca));
    signed_mul_narrow #(.W(W)) m10 (.u(xb), .v(yd), .p(p_bd));
    signed_mul_narrow #(.W(W)) m11 (.u(xd), .v(yb), .p(p_db));
    signed_mul_narrow #(.W(W)) m12 (.u(xa), .v(yd), .p(p_ad));
    signed_mul_narrow #(.W(W)) m13 (.u(xd), .v(ya), .p(p_da));
    signed_mul_narrow #(.W(W)) m14 (.u(xb), .v(yc), .p(p_bc));
    signed_mul_narrow #(.W(W)) m15 (.u(xc), .v(yb), .p(p_cb));

    function automatic logic signed [OW-1:0] ext69(input logic signed [2*W-1:0] p);
        ext69 = $signed({{5{p[2*W-1]}}, p});
    endfunction

    logic signed [OW-1:0] comb_a, comb_b, comb_c, comb_d;

    always_comb begin
        comb_a = ext69(p_aa) + ext69(p_bb) + ((ext69(p_cc) + ext69(p_dd)) <<< 1);
        comb_b = ext69(p_ab) + ext69(p_ba) + ext69(p_bb)
               + ((ext69(p_cd) + ext69(p_dc) + ext69(p_dd)) <<< 1);
        comb_c = ext69(p_ac) + ext69(p_ca) + ext69(p_bd) + ext69(p_db);
        comb_d = ext69(p_ad) + ext69(p_da) + ext69(p_bc)
               + ext69(p_cb) + ext69(p_bd) + ext69(p_db);
    end

    always_ff @(posedge clk) begin
        if (rst) begin
            valid_out <= 1'b0;
            za <= '0; zb <= '0; zc <= '0; zd <= '0;
        end else begin
            valid_out <= valid_in;
            za <= comb_a; zb <= comb_b; zc <= comb_c; zd <= comb_d;
        end
    end
endmodule
