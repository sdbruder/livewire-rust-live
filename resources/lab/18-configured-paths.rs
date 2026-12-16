// Application configuration:
// livewire.component_locations.push("resources/views/located".to_owned());
// livewire.component_namespaces.insert("configured".to_owned(), "resources/views/configured".to_owned());

#[derive(Default, LivewireComponent)]
#[livewire(view = "located-card")] // resources/views/located/located-card.livewire
pub struct LocatedCard {
    pub count: i64,
}

#[derive(Default, LivewireComponent)]
#[livewire(view = "configured::card")] // resources/views/configured/card.livewire
pub struct NamespacedCard {
    pub count: i64,
}
