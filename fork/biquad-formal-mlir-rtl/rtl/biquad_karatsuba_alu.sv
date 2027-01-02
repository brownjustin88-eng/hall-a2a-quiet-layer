`timescale 1ns/1ps

module biquad_karatsuba_alu #(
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
    localparam int M12_W = 2 * W + 2;
    localparam int M3_W  = 2 * (W + 1) + 2; // 2*W + 4

    logic signed [W:0] ab_0, ab_1, cd_0, cd_1;
    assign ab_0 = $signed({xa[W-1], xa}) + $signed({xc[W-1], xc});
    assign ab_1 = $signed({xb[W-1], xb}) + $signed({xd[W-1], xd});
    assign cd_0 = $signed({ya[W-1], ya}) + $signed({yc[W-1], yc});
    assign cd_1 = $signed({yb[W-1], yb}) + $signed({yd[W-1], yd});

    logic signed [M12_W-1:0] m1_0, m1_1, m2_0, m2_1;
    logic signed [M3_W-1:0]  m3_0, m3_1;

    zphi_karatsuba_mul #(.IW(W), .OW(M12_W)) u_m1 (
        .u0(xa), .u1(xb), .v0(ya), .v1(yb), .r0(m1_0), .r1(m1_1)
    );

    zphi_karatsuba_mul #(.IW(W), .OW(M12_W)) u_m2 (
        .u0(xc), .u1(xd), .v0(yc), .v1(yd), .r0(m2_0), .r1(m2_1)
    );

    zphi_karatsuba_mul #(.IW(W + 1), .OW(M3_W)) u_m3 (
        .u0(ab_0), .u1(ab_1), .v0(cd_0), .v1(cd_1), .r0(m3_0), .r1(m3_1)
    );

    logic signed [OW-1:0] m1_0_e, m1_1_e, m2_0_e, m2_1_e;
    logic signed [OW-1:0] m2_0_x2, m2_1_x2, m3_0_e, m3_1_e;
    logic signed [OW-1:0] comb_a, comb_b, comb_c, comb_d;

    assign m1_0_e  = $signed({{3{m1_0[M12_W-1]}}, m1_0});
    assign m1_1_e  = $signed({{3{m1_1[M12_W-1]}}, m1_1});
    assign m2_0_e  = $signed({{3{m2_0[M12_W-1]}}, m2_0});
    assign m2_1_e  = $signed({{3{m2_1[M12_W-1]}}, m2_1});
    assign m2_0_x2 = $signed({{2{m2_0[M12_W-1]}}, m2_0, 1'b0}); // free wire shift << 1
    assign m2_1_x2 = $signed({{2{m2_1[M12_W-1]}}, m2_1, 1'b0});
    assign m3_0_e  = $signed({m3_0[M3_W-1], m3_0});
    assign m3_1_e  = $signed({m3_1[M3_W-1], m3_1});

    assign comb_a = m1_0_e + m2_0_x2;
    assign comb_b = m1_1_e + m2_1_x2;
    assign comb_c = m3_0_e - m1_0_e - m2_0_e;
    assign comb_d = m3_1_e - m1_1_e - m2_1_e;

    always_ff @(posedge clk) begin
        if (rst) begin
            valid_out <= 1'b0;
            za <= '0; zb <= '0; zc <= '0; zd <= '0;
        end else begin
            valid_out <= valid_in;
            za <= comb_a;
            zb <= comb_b;
            zc <= comb_c;
            zd <= comb_d;
        end
    end
endmodule
