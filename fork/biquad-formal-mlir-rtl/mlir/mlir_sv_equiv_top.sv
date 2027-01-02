`timescale 1ns/1ps

module mlir_sv_equiv_top (
    input  logic               clk,
    input  logic               rst,
    input  logic               valid_in,
    input  logic signed [31:0] xa, xb, xc, xd,
    input  logic signed [31:0] ya, yb, yc, yd,
    output logic               valid_out,
    output logic signed [68:0] ref_ma, ref_mb, ref_mc, ref_md,
    output logic signed [68:0] mlir_ma, mlir_mb, mlir_mc, mlir_md,
    output logic signed [38:0] ref_ua, ref_ub, ref_uc, ref_ud,
    output logic signed [38:0] mlir_ua, mlir_ub, mlir_uc, mlir_ud
);
    biquad_tile_top u_ref (
        .clk(clk), .rst(rst), .valid_in(valid_in), .uni_mode(2'b00),
        .xa(xa), .xb(xb), .xc(xc), .xd(xd),
        .ya(ya), .yb(yb), .yc(yc), .yd(yd),
        .valid_out(valid_out),
        .ma(ref_ma), .mb(ref_mb), .mc(ref_mc), .md(ref_md),
        .ua(ref_ua), .ub(ref_ub), .uc(ref_uc), .ud(ref_ud)
    );

    logic [68:0] c_ma, c_mb, c_mc, c_md;
    logic [38:0] c_ua, c_ub, c_uc, c_ud;

    biquad_mlir_karatsuba_comb u_mlir_mul (
        .xa(xa), .xb(xb), .xc(xc), .xd(xd),
        .ya(ya), .yb(yb), .yc(yc), .yd(yd),
        .za(c_ma), .zb(c_mb), .zc(c_mc), .zd(c_md)
    );

    biquad_mlir_rcore_comb u_mlir_rc (
        .xa(xa), .xb(xb), .xc(xc), .xd(xd),
        .ya(c_ua), .yb(c_ub), .yc(c_uc), .yd(c_ud)
    );

    always_ff @(posedge clk) begin
        if (rst) begin
            mlir_ma <= '0; mlir_mb <= '0; mlir_mc <= '0; mlir_md <= '0;
            mlir_ua <= '0; mlir_ub <= '0; mlir_uc <= '0; mlir_ud <= '0;
        end else begin
            mlir_ma <= c_ma; mlir_mb <= c_mb; mlir_mc <= c_mc; mlir_md <= c_md;
            mlir_ua <= c_ua; mlir_ub <= c_ub; mlir_uc <= c_uc; mlir_ud <= c_ud;
        end
    end
endmodule
