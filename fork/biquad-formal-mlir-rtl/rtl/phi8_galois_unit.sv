`timescale 1ns/1ps

module phi8_galois_unit #(
    parameter int W  = 32,
    parameter int OW = W + 7 // max scalar factor is 55 < 2^6; +7 signed bits guarantees zero overflow
) (
    input  logic                 clk,
    input  logic                 rst,
    input  logic [1:0]           mode, // 00: *R_core, 01: *R_core^-1, 10: sigma_phi, 11: sigma_sqrt2
    input  logic signed [W-1:0]  xa, xb, xc, xd,
    output logic signed [OW-1:0] ya, yb, yc, yd
);
    // Two parallel multiplier-free 8-stage Fibonacci cascades: (xa, xb) and (xc, xd)
    logic signed [OW-1:0] fwd_a [0:8], fwd_b [0:8], fwd_c [0:8], fwd_d [0:8];
    logic signed [OW-1:0] inv_a [0:8], inv_b [0:8], inv_c [0:8], inv_d [0:8];

    assign fwd_a[0] = $signed({{7{xa[W-1]}}, xa});
    assign fwd_b[0] = $signed({{7{xb[W-1]}}, xb});
    assign fwd_c[0] = $signed({{7{xc[W-1]}}, xc});
    assign fwd_d[0] = $signed({{7{xd[W-1]}}, xd});

    assign inv_a[0] = fwd_a[0];
    assign inv_b[0] = fwd_b[0];
    assign inv_c[0] = fwd_c[0];
    assign inv_d[0] = fwd_d[0];

    genvar s;
    generate
        for (s = 0; s < 8; s = s + 1) begin : gen_fib8
            // Forward step (* phi): (x0, x1) -> (x1, x0 + x1)
            assign fwd_a[s+1] = fwd_b[s];
            assign fwd_b[s+1] = fwd_a[s] + fwd_b[s];
            assign fwd_c[s+1] = fwd_d[s];
            assign fwd_d[s+1] = fwd_c[s] + fwd_d[s];

            // Backward step (* phi^-1): (x0, x1) -> (x1 - x0, x0)
            assign inv_a[s+1] = inv_b[s] - inv_a[s];
            assign inv_b[s+1] = inv_a[s];
            assign inv_c[s+1] = inv_d[s] - inv_c[s];
            assign inv_d[s+1] = inv_c[s];
        end
    endgenerate

    logic signed [OW-1:0] comb_a, comb_b, comb_c, comb_d;
    always_comb begin
        unique case (mode)
            2'b00: begin // * R_core = phi^8
                comb_a = fwd_a[8]; comb_b = fwd_b[8];
                comb_c = fwd_c[8]; comb_d = fwd_d[8];
            end
            2'b01: begin // * R_core^-1 = phi^-8
                comb_a = inv_a[8]; comb_b = inv_b[8];
                comb_c = inv_c[8]; comb_d = inv_d[8];
            end
            2'b10: begin // sigma_phi: phi -> 1 - phi
                comb_a = fwd_a[0] + fwd_b[0]; comb_b = -fwd_b[0];
                comb_c = fwd_c[0] + fwd_d[0]; comb_d = -fwd_d[0];
            end
            2'b11: begin // sigma_sqrt2: sqrt2 -> -sqrt2
                comb_a = fwd_a[0];  comb_b = fwd_b[0];
                comb_c = -fwd_c[0]; comb_d = -fwd_d[0];
            end
        endcase
    end

    always_ff @(posedge clk) begin
        if (rst) begin
            ya <= '0; yb <= '0; yc <= '0; yd <= '0;
        end else begin
            ya <= comb_a; yb <= comb_b; yc <= comb_c; yd <= comb_d;
        end
    end
endmodule
