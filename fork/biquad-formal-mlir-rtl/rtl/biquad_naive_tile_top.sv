`timescale 1ns/1ps

module biquad_naive_tile_top (
    input  logic               clk,
    input  logic               rst,
    input  logic               valid_in,
    input  logic [1:0]         uni_mode,
    input  logic signed [31:0] xa, xb, xc, xd,
    input  logic signed [31:0] ya, yb, yc, yd,
    output logic               valid_out,
    output logic signed [68:0] ma, mb, mc, md,
    output logic signed [38:0] ua, ub, uc, ud
);
    biquad_naive_alu #(.W(32), .OW(69)) u_alu (
        .clk(clk), .rst(rst), .valid_in(valid_in),
        .xa(xa), .xb(xb), .xc(xc), .xd(xd),
        .ya(ya), .yb(yb), .yc(yc), .yd(yd),
        .valid_out(valid_out),
        .za(ma), .zb(mb), .zc(mc), .zd(md)
    );

    phi8_galois_unit #(.W(32), .OW(39)) u_uni (
        .clk(clk), .rst(rst), .mode(uni_mode),
        .xa(xa), .xb(xb), .xc(xc), .xd(xd),
        .ya(ua), .yb(ub), .yc(uc), .yd(ud)
    );
endmodule
