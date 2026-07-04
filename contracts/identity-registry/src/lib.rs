//! Identity Registry contract.
//!
//! MiHashport lets people send, receive, and swap on Stellar from inside a
//! WhatsApp chat. Chat users are identified by their phone number, not by a
//! raw Stellar address — this contract is the on-chain mapping between the
//! two. The backend hashes a verified WhatsApp phone number off-chain and
//! never submits the raw number on-chain; only the resulting hash is stored.
#![no_std]

use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, BytesN, Env, Symbol};

/// Storage keys for the registry.
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    /// phone_hash -> Address currently bound to that identity.
    Owner(BytesN<32>),
    /// Address -> phone_hash currently bound to that address (reverse lookup).
    Identity(Address),
    /// The address allowed to administer the registry (e.g. dispute resolution).
    Admin,
}

/// Errors returned by the registry.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// Contract storage has already been initialized.
    AlreadyInitialized = 1,
    /// Contract storage has not been initialized yet.
    NotInitialized = 2,
    /// No address is registered for the given phone hash.
    IdentityNotFound = 3,
    /// The phone hash is already bound to a different address.
    AlreadyRegistered = 4,
    /// The caller does not have permission to perform this action.
    Unauthorized = 5,
}

/// Event topic published when a phone hash is bound to a new address
/// (first registration or re-binding after `update`).
const REGISTERED: Symbol = soroban_sdk::symbol_short!("registrd");
/// Event topic published when a phone hash binding is removed.
const UNREGISTERED: Symbol = soroban_sdk::symbol_short!("unregstr");

#[contract]
pub struct IdentityRegistry;

#[contractimpl]
impl IdentityRegistry {
    /// One-time setup. `admin` may later be used for dispute resolution
    /// (e.g. re-binding an identity when a user loses their device).
    pub fn initialize(env: Env, admin: Address) -> Result<(), Error> {
        if env.storage().instance().has(&DataKey::Admin) {
            return Err(Error::AlreadyInitialized);
        }
        env.storage().instance().set(&DataKey::Admin, &admin);
        Ok(())
    }

    /// Bind `phone_hash` to `owner`. Must be authorized by `owner`. Fails if
    /// the hash is already bound to a different address — call `update` to
    /// re-bind instead.
    pub fn register(env: Env, owner: Address, phone_hash: BytesN<32>) -> Result<(), Error> {
        owner.require_auth();

        let key = DataKey::Owner(phone_hash.clone());
        if let Some(existing) = env.storage().persistent().get::<_, Address>(&key) {
            if existing != owner {
                return Err(Error::AlreadyRegistered);
            }
            return Ok(());
        }

        env.storage().persistent().set(&key, &owner);
        env.storage()
            .persistent()
            .set(&DataKey::Identity(owner.clone()), &phone_hash);

        env.events()
            .publish((REGISTERED, phone_hash), owner);
        Ok(())
    }

    /// Resolve the Stellar address currently bound to `phone_hash`.
    pub fn resolve(env: Env, phone_hash: BytesN<32>) -> Result<Address, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Owner(phone_hash))
            .ok_or(Error::IdentityNotFound)
    }

    /// Look up the phone hash currently bound to `owner`, if any.
    pub fn resolve_reverse(env: Env, owner: Address) -> Result<BytesN<32>, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Identity(owner))
            .ok_or(Error::IdentityNotFound)
    }

    /// Re-bind `phone_hash` to `new_owner`. Must be authorized by whichever
    /// address currently owns the hash (a lost-device recovery flow that
    /// routes through the admin is intended for a later phase).
    pub fn update(env: Env, phone_hash: BytesN<32>, new_owner: Address) -> Result<(), Error> {
        let key = DataKey::Owner(phone_hash.clone());
        let current: Address = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::IdentityNotFound)?;
        current.require_auth();

        env.storage()
            .persistent()
            .remove(&DataKey::Identity(current));
        env.storage().persistent().set(&key, &new_owner);
        env.storage()
            .persistent()
            .set(&DataKey::Identity(new_owner.clone()), &phone_hash);

        env.events()
            .publish((REGISTERED, phone_hash), new_owner);
        Ok(())
    }

    /// Remove the binding for `phone_hash`. Must be authorized by the
    /// current owner.
    pub fn unregister(env: Env, phone_hash: BytesN<32>) -> Result<(), Error> {
        let key = DataKey::Owner(phone_hash.clone());
        let current: Address = env
            .storage()
            .persistent()
            .get(&key)
            .ok_or(Error::IdentityNotFound)?;
        current.require_auth();

        env.storage().persistent().remove(&key);
        env.storage()
            .persistent()
            .remove(&DataKey::Identity(current));

        env.events().publish((UNREGISTERED,), phone_hash);
        Ok(())
    }
}

#[cfg(test)]
mod test;
