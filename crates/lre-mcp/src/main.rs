#![forbid(unsafe_code)]
fn main()->std::io::Result<()> {
    lre_mcp::serve(std::io::stdin().lock(),std::io::stdout().lock())
}
