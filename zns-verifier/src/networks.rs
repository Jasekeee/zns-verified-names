//! Registry identity per network, pinned from source rather than read from a resolver.
//!
//! Source: github.com/zcashme/zns-resolver @ b5a1ccb78eafe4c3b360f98611906d128496bc08,
//! `src/main.rs` lines 36-63 (`UFVK`, `TREASURY_ADDRESS`, `MINT_BIRTHDAY`).
//! The same viewing keys appear in that repo's SDKs (`sdk/rust/src/networks.rs`,
//! `sdk/typescript/src/zns.ts`). A resolver whose `status.viewing_key` differs
//! from these is reported as an alarm, never adopted.

use zcash_protocol::consensus::Network;

/// One ZNS deployment: the chain it lives on and the registry it is.
#[derive(Debug, Clone, Copy)]
pub struct ZnsNetwork {
    /// Short name used on the command line.
    pub name: &'static str,
    /// Zcash consensus network.
    pub network: Network,
    /// Registry unified full viewing key, published by the mint.
    pub registry_ufvk: &'static str,
    /// Mint treasury address (informational).
    pub treasury_address: &'static str,
    /// First block that can hold registry notes (rebind anchor block).
    pub mint_birthday: u32,
    /// Public resolver endpoints, as listed by the zcashname-sdk.
    pub default_resolvers: &'static [&'static str],
}

/// Zcash mainnet deployment (read-only use in this project).
pub const MAINNET: ZnsNetwork = ZnsNetwork {
    name: "mainnet",
    network: Network::MainNetwork,
    registry_ufvk: "uview1209ld9y4fr2sel9q87kfjg7xm2sy53e3qf7dvcw3w8jwhhjpldl8z0vk0a6hveg4jk7xcn0rc9mr8yg77djfpc0uxrm5pqzt8q7ul4w0nvs3x5q9vmk9nm2crywtqaealek4mp47ur7ywu7g4g4xcdlwv6gnqzvu5panv5je2ps6rxmx4856unlt5wde8fpz8uhrqchmwhn2j252h3cyx5phad877xezerm6ex8l5kcfjw02ll7m0nspfufamh3ae9ea48395elptspnv6vvc70j2gcjrdze9syt8kpr2kc67flvg8687thdkpha7lpt9r4p9wjty90q2v2yjanqsr2zrecrqs7lfx9cpkmshf7jyh2vvwfqnyzwtpuy7p72hm2mjhperdafvm9u5rwa6s6urcy0uw30f687e3jnmas45qfqtwyz39kf6kxklfrdn7t4hkz56jegmlr8s8hwmt9wa8vz8zlmm76lrmzyj82nzpeqfu572njq",
    treasury_address: "u1f68wxdxsrswjl04kcc397a9ljedg88rl8dgazrk8l9v8jx6t3gqsktvqyvmc3ypgf4pum03q4ftvy5s0fe803nrxm8kw6dgzlvnv83nv",
    mint_birthday: 3_575_820,
    default_resolvers: &["https://main.zcashnames.com", "https://light.zcash.me/zns-mainnet"],
};

/// Zcash testnet deployment.
pub const TESTNET: ZnsNetwork = ZnsNetwork {
    name: "testnet",
    network: Network::TestNetwork,
    registry_ufvk: "uviewtest1gkq78nsemsvs4qekadrv6qlqdmvcv2cct8k3c8cwycedpk90p8rtkx24qe8q73gg2ark8crqmmaavrerf7cxu0sp50an54crmeaalfxl72aetxnr89ksad4lvxzmnkyejhhwn65euzamt9wsukgfemeayhcesreasarmq600lfeju3qenh05e5e5cz6nhhsw3cfdcd3d08d0nxswxmkkxl2fq0hzv6t5dm3ftnz4y76236a49v3us4uq2tlsewf86tjtfwm6kue348me04rm7dw6uawv8myw7t5tyx2t453clhjz5f55lvh7hnvr8g8zt8lf4sy5rzq23ntp7g5ly6kyz2nkwfek06llhjtuz2fft9rg6cuuwg4n7299vajnmq6swg3sf563r0jjzuwuvfpjhmfmydar9dcu3fkuawt6u8qu08vhg5mthrcggrjuhht6f0perh0tqmdfrtgzvhjymay7h9ymvfxgd4r56uz6zrsf5gnvw5jy",
    treasury_address: "utest1tquw9k9qlsphhf30tau2qh758vfvf7xkvjea3rlc5mj4cjscgzfzgjeafjnl7r8tvv0akq3v2ze5q0azf4lnd4vf7kusrfensdsrr7tsgruvuqk0dv0hepnrk0pzgz3fj0mxc0lr29yf65nkwvw74gzep4792rkqa769lxl0sua09s0r",
    mint_birthday: 4_619_162,
    default_resolvers: &["https://light.zcash.me/zns-testnet"],
};

/// Looks a deployment up by its command-line name.
pub fn by_name(name: &str) -> Option<ZnsNetwork> {
    match name {
        "mainnet" | "main" => Some(MAINNET),
        "testnet" | "test" => Some(TESTNET),
        _ => None,
    }
}
