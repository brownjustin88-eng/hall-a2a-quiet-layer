# Usage: openroad -exit openroad_flow.tcl
# Set PDK_LEF, CELL_LEF, and LIB_FILE for Sky130HD or ASAP7 before running.
read_lef $::env(PDK_LEF)
read_lef $::env(CELL_LEF)
read_liberty $::env(LIB_FILE)
read_verilog biquad_tile_synth.v
link_design biquad_tile_top

# Target 500 MHz (2.0 ns period) on Sky130 / 2.0 GHz (0.5 ns) on ASAP7
create_clock -name clk -period 2.0 [get_ports clk]
set_input_delay  0.2 -clock clk [all_inputs]
set_output_delay 0.2 -clock clk [all_outputs]

initialize_floorplan -utilization 45 -aspect_ratio 1.0 -core_space 4
global_placement -density 0.65
detailed_placement
clock_tree_synthesis -root_buf BUF_X4 -buf_list {BUF_X2 BUF_X4 BUF_X8}
detailed_placement
global_route
detailed_route

report_checks -path_delay max -fields {slew cap input_pins nets} -digits 4
report_tns
report_wns
report_design_area
