`timescale 1ns/1ps

module biquad_equiv_top #(
    parameter int W  = 32,
    parameter int OW = 2 * W + 5
) (
    input  logic                 clk,
    input  logic                 rst,
    input  logic                 valid_in,
    input  logic signed [W-1:0]  xa, xb, xc, xd,
    input  logic signed [W-1:0]  ya, yb, yc, yd,
    output logic                 valid_k,
    output logic                 valid_n,
    output logic                 mismatch,
    output logic signed [OW-1:0] ka, kb, kc, kd,
    output logic signed [OW-1:0] na, nb, nc, nd
);
    biquad_karatsuba_alu #(.W(W), .OW(OW)) u_karat (
        .clk(clk), .rst(rst), .valid_in(valid_in),
        .xa(xa), .xb(xb), .xc(xc), .xd(xd),
        .ya(ya), .yb(yb), .yc(yc), .yd(yd),
        .valid_out(valid_k), .za(ka), .zb(kb), .zc(kc), .zd(kd)
    );

    biquad_naive_alu #(.W(W), .OW(OW)) u_naive (
        .clk(clk), .rst(rst), .valid_in(valid_in),
        .xa(xa), .xb(xb), .xc(xc), .xd(xd),
        .ya(ya), .yb(yb), .yc(yc), .yd(yd),
        .valid_out(valid_n), .za(na), .zb(nb), .zc(nc), .zd(nd)
    );

    assign mismatch = (valid_k != valid_n) ||
                      (valid_k && ((ka != na) || (kb != nb) || (kc != nc) || (kd != nd)));
endmodule
