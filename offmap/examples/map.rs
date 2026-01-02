use offmap::OffloadedHashMap;
use rkyv::{Archive, Deserialize, Serialize};
use std::time::Instant;

#[derive(Archive, Deserialize, Serialize, Debug, Clone)]
struct Person {
    name: String,
    age: u32,
    email: String,
    address: String,
    phone: String,
    bio: String,
    favorite_pet: Pet,
    pet_names: Vec<String>,
}

#[derive(Archive, Deserialize, Serialize, Debug, Clone)]
enum Pet {
    FuckinAllOfThem,
}

impl Person {
    fn new(id: usize) -> Self {
        Person {
            name: format!("name-{}", id),
            age: (id % 100) as u32,
            email: format!("person{}@example.com", id),
            address: format!("{} Main Street, City {}, State, Country, ZIP {}", id, id % 1000, 10000 + id % 90000),
            phone: format!("+1-555-{:03}-{:04}", id % 1000, id % 10000),
            bio: "There shall be any kind of test here about you, your life, your work, your hobbies, your interests, your dreams, your fears, your aspirations, your achievements, your failures, your successes, your challenges, your adventures, your experiences, your stories, your memories, your thoughts, your feelings, your emotions, your beliefs, your values, your principles, your ethics, your morals, your culture, your traditions, your customs, your habits, your routines, your lifestyle, your personality, your character, your identity, your uniqueness, your individuality, your authenticity, your originality, your creativity, your imagination, your innovation, your inspiration, your motivation, your passion, your drive, your determination, your perseverance, your resilience, your strength, your courage, your bravery, your confidence, your self-esteem, your self-worth.".to_owned(),
            favorite_pet: Pet::FuckinAllOfThem,
            pet_names: vec![
                "Rony".to_string(),
                "Dashi".to_string(),
            ],
        }
    }
}

fn benchmark_insertion(
    map: &mut OffloadedHashMap<String, Person>,
    count: usize,
) -> std::time::Duration {
    println!("Starting insertion benchmark with {} objects...", count);

    let start = Instant::now();

    for i in 0..count {
        let person = Person::new(i);
        map.insert(person.name.clone(), &person);
    }

    start.elapsed()
}

fn benchmark_retrieval(
    map: &OffloadedHashMap<String, Person>,
    count: usize,
) -> (std::time::Duration, usize) {
    println!("Starting retrieval benchmark with {} objects...", count);

    let start = Instant::now();
    let mut found = 0;

    for i in (0..count).rev() {
        let key = format!("name-{i}");
        if map.get(&key).is_some() {
            found += 1;
        }
    }

    (start.elapsed(), found)
}

fn main() {
    let object_count: usize = 20_000_000;
    // param is max capacity per offloaded file
    let mut map: OffloadedHashMap<String, Person> = OffloadedHashMap::new(1024 * 1024 * 1024 * 2);

    println!("--- INSERTION BENCHMARK ---");
    let insert_total_dur = benchmark_insertion(&mut map, object_count);
    let insert_duration = insert_total_dur.as_secs_f64() / object_count as f64;
    let insert_throughput = object_count as f64 / insert_total_dur.as_secs_f64();
    println!(
        r#"

    INSERTION
        Time taken:             {insert_total_dur:.2?}
        Total objects inserted: {object_count}
        Insert rate:            {insert_throughput} objects/sec
        Avg insert duration:    {insert_duration}

    "#
    );

    println!("--- RANDOM RETRIEVAL BENCHMARK ---");
    let (get_total_duration, found) = benchmark_retrieval(&map, object_count);
    let get_duration = get_total_duration.as_secs_f64() / object_count as f64;
    let get_throughput = object_count as f64 / get_total_duration.as_secs_f64();

    println!(
        r#"

    RETRIEVAL
        Time taken:              {get_total_duration:.2?}
        Total objects retrieved: {object_count}
        found:                   {found}
        Get rate:                {get_throughput} objects/sec
        Avg get duration:        {get_duration}

    "#
    );

    println!("Benchmark complete");

    println!("STATS: \n{:#?}", map.offloader().storage_stats());

    let start = Instant::now();
    drop(map);
    println!("\nDropping the map took: {:?}", start.elapsed());
}
