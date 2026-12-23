use std::io::Cursor;

use bevy::asset::io::Reader;
use bevy::asset::{AssetLoader, LoadContext};
use bevy::audio::{Decodable, Source};
use bevy::prelude::*;
use rodio::buffer::SamplesBuffer;

/// A short sound unpacked once while loading. Bevy's own `AudioSource` unpacks the file on the main
/// thread at every start, which a firefight does dozens of times a second.
#[derive(Asset, TypePath)]
pub struct DecodedSound(SamplesBuffer);

impl DecodedSound {
    fn from_file(bytes: Vec<u8>) -> Result<Self, BevyError> {
        let decoder = rodio::Decoder::builder()
            .with_byte_len(bytes.len() as u64)
            .with_data(Cursor::new(bytes))
            .build()?;
        let (channels, sample_rate) = (decoder.channels(), decoder.sample_rate());
        let samples: Vec<_> = decoder.collect();
        Ok(Self(SamplesBuffer::new(channels, sample_rate, samples)))
    }
}

impl Decodable for DecodedSound {
    type Decoder = SamplesBuffer;

    fn decoder(&self) -> Self::Decoder {
        self.0.clone()
    }
}

#[derive(Default, TypePath)]
pub struct DecodedSoundLoader;

impl AssetLoader for DecodedSoundLoader {
    type Asset = DecodedSound;
    type Settings = ();
    type Error = BevyError;

    async fn load(
        &self,
        reader: &mut dyn Reader,
        _settings: &Self::Settings,
        _load_context: &mut LoadContext<'_>,
    ) -> Result<DecodedSound, Self::Error> {
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes).await?;
        DecodedSound::from_file(bytes)
    }

    fn extensions(&self) -> &[&str] {
        &["ogg"]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unpacked_effect_plays_exactly_what_its_file_holds() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/assets/audio/sfx/rifle_shot_1.ogg"
        );
        let bytes = std::fs::read(path).unwrap();
        let from_file = AudioSource {
            bytes: bytes.clone().into(),
        }
        .decoder();
        let unpacked = DecodedSound::from_file(bytes).unwrap();

        assert_eq!(unpacked.decoder().channels(), from_file.channels());
        assert_eq!(unpacked.decoder().sample_rate(), from_file.sample_rate());
        let expected: Vec<_> = from_file.collect();
        assert!(!expected.is_empty());
        assert!(unpacked.decoder().eq(expected.iter().copied()));
        assert!(unpacked.decoder().eq(expected.iter().copied()));
    }

    #[test]
    fn a_damaged_file_is_refused_instead_of_crashing_the_game() {
        assert!(DecodedSound::from_file(b"not a sound".to_vec()).is_err());
    }
}
