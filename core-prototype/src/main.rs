use nrm_core_prototype::{Chain, GenesisAllocation, Transaction};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut chain = Chain::new(vec![GenesisAllocation {
        recipient: "alice".to_owned(),
        amount: 100,
    }])?;

    let block = chain.build_block(
        1,
        vec![Transaction::Transfer {
            sender: "alice".to_owned(),
            recipient: "bob".to_owned(),
            amount: 25,
            nonce: 0,
        }],
    )?;
    chain.append_block(block)?;

    println!(
        "LOCAL PROTOTYPE ONLY — height {}, block {}, alice={}, bob={}",
        chain.tip().height,
        chain.tip().hash,
        chain.balance_of("alice"),
        chain.balance_of("bob")
    );
    Ok(())
}
