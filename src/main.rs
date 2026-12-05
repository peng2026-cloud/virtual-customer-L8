use rand::Rng;
use serde::{Deserialize, Serialize};
use std::env;
use std::thread;
use std::time::{Duration, Instant};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let order_service_url =
        env::var("ORDER_SERVICE_URL").unwrap_or_else(|_| "http://localhost:3000".to_string());

    let orders_per_hour: u64 = env::var("ORDERS_PER_HOUR")
        .unwrap_or_else(|_| "1".to_string())
        .parse()
        .unwrap_or(1);

    if orders_per_hour == 0 {
        println!("Please set the ORDERS_PER_HOUR environment variable");
        std::process::exit(1);
    }

    // The catalog comes from product-service, so every order uses real product ids and prices.
    let product_service_url = env::var("PRODUCT_SERVICE_URL")
        .unwrap_or_else(|_| "http://localhost:3002/".to_string());

    println!("Orders to submit per hour: {}", orders_per_hour);

    let minutes: f64 = 60.0;
    let seconds: f64 = 60.0;

    // calculate the time between orders in seconds
    let order_submission_interval: f64 = (minutes / (orders_per_hour as f64)) * seconds;
    println!(
        "Order submission interval: {} seconds",
        order_submission_interval
    );

    // time to sleep between orders
    let sleep_duration = Duration::from_secs_f64(order_submission_interval);
    println!("Sleep duration between orders: {:?}", sleep_duration);

    // order counter
    let mut order_counter = 0;

    // keep track of how long we've been running
    let start_time = Instant::now();

    let client = reqwest::blocking::Client::new();
    loop {
        order_counter += 1;

        // generate a random customer id
        let customer_id = (rand::thread_rng().gen_range(1000000000..2147483647)).to_string();

        // load the current catalog; skip this round if product-service is not reachable
        let catalog: Vec<Product> = match client
            .get(product_service_url.clone())
            .send()
            .and_then(|r| r.error_for_status())
            .and_then(|r| r.text())
        {
            Ok(body) => serde_json::from_str(&body).unwrap_or_default(),
            Err(err) => {
                println!("Failed to load the catalog: {}", err);
                Vec::new()
            }
        };
        if catalog.is_empty() {
            thread::sleep(sleep_duration);
            continue;
        }

        // 1 to 3 different products, 1 to 2 units each, at the catalog price
        let number_of_items = rand::thread_rng().gen_range(1..=3);
        let mut items: Vec<Item> = Vec::new();
        while items.len() < number_of_items.min(catalog.len()) {
            let product = &catalog[rand::thread_rng().gen_range(0..catalog.len())];
            if items.iter().any(|i| i.product_id == product.id) {
                continue;
            }
            items.push(Item {
                product_id: product.id,
                quantity: rand::thread_rng().gen_range(1..=2),
                price: product.price,
            });
        }

        let order = Order { customer_id, items };
        let serialized_order = serde_json::to_string(&order)?;

        let response = client
            .post(order_service_url.clone())
            .header("Content-Type", "application/json")
            .body(serialized_order.clone())
            .send()
            .and_then(|response| response.error_for_status());

        match response {
            Ok(res) => {
                // Handle successful response
                let elapsed_time = start_time.elapsed();

                // print the order details
                println!(
                    "Order {} sent at {:.2?} with status of {}. {}",
                    order_counter,
                    elapsed_time,
                    res.status(),
                    serialized_order
                );
            }
            Err(err) => {
                // Handle error
                println!("Failed to submit order: {}", err);
            }
        }

        thread::sleep(sleep_duration);
    }
}

#[derive(Serialize, Debug)]
struct Order {
    #[serde(rename = "customerId")]
    customer_id: String,
    items: Vec<Item>,
}

#[derive(Serialize, Debug)]
struct Item {
    #[serde(rename = "productId")]
    product_id: u32,
    quantity: u32,
    price: f32,
}

#[derive(Deserialize, Debug)]
struct Product {
    id: u32,
    price: f32,
}
