use super::*;
use soroban_sdk::testutils::Address as _;
use soroban_sdk::Env;

fn setup() -> (Env, IdentityRegistryClient<'static>, Address) {
    let env = Env::default();
    env.mock_all_auths();

    let admin = Address::generate(&env);
    let contract_id = env.register(IdentityRegistry, ());
    let client = IdentityRegistryClient::new(&env, &contract_id);
    client.initialize(&admin);

    (env, client, admin)
}

fn hash(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

#[test]
fn register_then_resolve() {
    let (env, client, _admin) = setup();
    let user = Address::generate(&env);
    let phone_hash = hash(&env, 1);

    client.register(&user, &phone_hash);

    assert_eq!(client.resolve(&phone_hash), user);
    assert_eq!(client.resolve_reverse(&user), phone_hash);
}

#[test]
fn register_is_idempotent_for_same_owner() {
    let (env, client, _admin) = setup();
    let user = Address::generate(&env);
    let phone_hash = hash(&env, 1);

    client.register(&user, &phone_hash);
    client.register(&user, &phone_hash);

    assert_eq!(client.resolve(&phone_hash), user);
}

#[test]
fn register_rejects_conflicting_owner() {
    let (env, client, _admin) = setup();
    let user = Address::generate(&env);
    let other = Address::generate(&env);
    let phone_hash = hash(&env, 1);

    client.register(&user, &phone_hash);

    let result = client.try_register(&other, &phone_hash);
    assert_eq!(result, Err(Ok(Error::AlreadyRegistered)));
}

#[test]
fn update_rebinds_to_new_owner() {
    let (env, client, _admin) = setup();
    let user = Address::generate(&env);
    let new_owner = Address::generate(&env);
    let phone_hash = hash(&env, 2);

    client.register(&user, &phone_hash);
    client.update(&phone_hash, &new_owner);

    assert_eq!(client.resolve(&phone_hash), new_owner);
    let old_reverse = client.try_resolve_reverse(&user);
    assert_eq!(old_reverse, Err(Ok(Error::IdentityNotFound)));
}

#[test]
fn unregister_removes_binding() {
    let (env, client, _admin) = setup();
    let user = Address::generate(&env);
    let phone_hash = hash(&env, 3);

    client.register(&user, &phone_hash);
    client.unregister(&phone_hash);

    let result = client.try_resolve(&phone_hash);
    assert_eq!(result, Err(Ok(Error::IdentityNotFound)));
}

#[test]
fn resolve_unknown_hash_fails() {
    let (env, client, _admin) = setup();
    let phone_hash = hash(&env, 9);

    let result = client.try_resolve(&phone_hash);
    assert_eq!(result, Err(Ok(Error::IdentityNotFound)));
}

#[test]
fn double_initialize_fails() {
    let (_env, client, admin) = setup();
    let result = client.try_initialize(&admin);
    assert_eq!(result, Err(Ok(Error::AlreadyInitialized)));
}
