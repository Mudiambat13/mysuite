//! Jeu de données volumineux pour les essais de charge et d'ergonomie (`mysuite seed-bulk [N]`).
//! TOUTES les valeurs sont fictives. La génération est déterministe : même N, mêmes données
//! (hors dates relatives à aujourd'hui, comme les fins de CDD ou les pointages récents).

use crate::auth::password;
use anyhow::{Result, bail};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, TimeZone, Utc, Weekday};
use rust_decimal::Decimal;
use sqlx::PgPool;
use uuid::Uuid;

pub const SLUG: &str = "volume";
const MAX_EMPLOYEES: usize = 5000;

const FIRST: [&str; 32] = [
    "Joseph",
    "Grâce",
    "David",
    "Esther",
    "Patrick",
    "Mireille",
    "Christian",
    "Nadine",
    "Jean",
    "Marie",
    "Pascal",
    "Sylvie",
    "Emmanuel",
    "Béatrice",
    "Samuel",
    "Rachel",
    "Olivier",
    "Chantal",
    "Fabrice",
    "Prisca",
    "Alain",
    "Josiane",
    "Trésor",
    "Divine",
    "Héritier",
    "Noëlla",
    "Gédéon",
    "Lydie",
    "Blaise",
    "Clarisse",
    "Dieudonné",
    "Éliane",
];
const LAST: [&str; 32] = [
    "Kasongo",
    "Mutombo",
    "Ilunga",
    "Kabila",
    "Mwamba",
    "Tshibanda",
    "Kalala",
    "Banza",
    "Mukendi",
    "Ngoy",
    "Kapend",
    "Lumbala",
    "Kitenge",
    "Mulumba",
    "Nkulu",
    "Kyungu",
    "Mbuyi",
    "Katanga",
    "Kazadi",
    "Musanda",
    "Mwenze",
    "Kilolo",
    "Numbi",
    "Sakina",
    "Lubaba",
    "Kamanda",
    "Mpoyi",
    "Tshisekedi",
    "Bukasa",
    "Makonga",
    "Kasanda",
    "Ndala",
];
const SITES: [(&str, &str); 6] = [
    ("Siège", "Lubumbashi"),
    ("Mine Kolwezi", "Kolwezi"),
    ("Usine Likasi", "Likasi"),
    ("Bureau Kinshasa", "Kinshasa"),
    ("Dépôt Fungurume", "Fungurume"),
    ("Poste frontière", "Kasumbalesa"),
];
const DEPARTMENTS: [&str; 9] = [
    "Opérations",
    "Production",
    "Maintenance",
    "Logistique",
    "Finance",
    "Ressources humaines",
    "Commercial",
    "Sécurité et environnement",
    "Informatique",
];
/// (intitulé, niveau, salaire mensuel minimal, maximal) en USD fictifs.
const AGENT_POSITIONS: [(&str, &str, i64, i64); 8] = [
    ("Agent d'exploitation", "Exécution", 450, 900),
    ("Opérateur", "Exécution", 500, 1000),
    ("Technicien", "Maîtrise", 800, 1500),
    ("Magasinier", "Exécution", 450, 800),
    ("Chauffeur", "Exécution", 500, 900),
    ("Comptable", "Maîtrise", 900, 1800),
    ("Assistant administratif", "Maîtrise", 700, 1300),
    ("Ingénieur", "Cadre", 1800, 3500),
];

/// Générateur xorshift64* : suffisant pour des données de test, sans dépendance supplémentaire.
struct Rng(u64);
impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    fn below(&mut self, n: usize) -> usize {
        (self.next() % n as u64) as usize
    }
    fn range(&mut self, lo: i64, hi: i64) -> i64 {
        lo + (self.next() % (hi - lo + 1) as u64) as i64
    }
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("date valide")
}

pub async fn run(pool: &PgPool, n: usize) -> Result<()> {
    if !(1..=MAX_EMPLOYEES).contains(&n) {
        bail!("nombre d'employés : 1 à {MAX_EMPLOYEES}");
    }
    if sqlx::query_scalar::<_, i64>("SELECT count(*) FROM tenants WHERE slug = $1")
        .bind(SLUG)
        .fetch_one(pool)
        .await?
        > 0
    {
        bail!("la société « {SLUG} » existe déjà (supprimez-la ou utilisez une base vide)");
    }
    let today = Utc::now().date_naive();
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15 ^ n as u64);
    let hash = password::hash(crate::seed::DEMO_PASSWORD)?;
    let mut tx = pool.begin().await?;

    let (tenant,): (Uuid,) = sqlx::query_as(
        "INSERT INTO tenants (name, slug, currency) VALUES ('Société Test Volume (fictive)', $1, 'USD') RETURNING id",
    )
    .bind(SLUG)
    .fetch_one(&mut *tx)
    .await?;

    // Comptes : un par rôle utile, plus deux managers et un employé liés à des fiches ci-dessous.
    let accounts = [
        ("rh@volume.test", "Hélène RH (volume)", "hr_admin"),
        (
            "paie1@volume.test",
            "Pierre Paie (volume)",
            "payroll_manager",
        ),
        (
            "paie2@volume.test",
            "Paula Paie (volume)",
            "payroll_manager",
        ),
        ("audit@volume.test", "Alain Auditeur (volume)", "auditor"),
        ("manager1@volume.test", "Marc Manager (volume)", "manager"),
        (
            "manager2@volume.test",
            "Mireille Manager (volume)",
            "manager",
        ),
        ("employe@volume.test", "Eva Employée (volume)", "employee"),
    ];
    let mut user_ids = Vec::new();
    for (email, name, role) in accounts {
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO users (email, password_hash, full_name) VALUES ($1,$2,$3) RETURNING id",
        )
        .bind(email)
        .bind(&hash)
        .bind(name)
        .fetch_one(&mut *tx)
        .await?;
        sqlx::query("INSERT INTO memberships (user_id, tenant_id, role) VALUES ($1,$2,$3)")
            .bind(id)
            .bind(tenant)
            .bind(role)
            .execute(&mut *tx)
            .await?;
        user_ids.push(id);
    }

    // Structure organisationnelle.
    let mut sites = Vec::new();
    for (name, city) in SITES {
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO sites (tenant_id, name, city) VALUES ($1,$2,$3) RETURNING id",
        )
        .bind(tenant)
        .bind(name)
        .bind(city)
        .fetch_one(&mut *tx)
        .await?;
        sites.push(id);
    }
    let mut depts = Vec::new();
    for name in DEPARTMENTS {
        let (id,): (Uuid,) =
            sqlx::query_as("INSERT INTO departments (tenant_id, name) VALUES ($1,$2) RETURNING id")
                .bind(tenant)
                .bind(name)
                .fetch_one(&mut *tx)
                .await?;
        depts.push(id);
    }
    // Sous-département : « Maintenance » regroupe une équipe électrique, pour tester l'arborescence.
    sqlx::query("INSERT INTO departments (tenant_id, name, parent_id) VALUES ($1,'Maintenance électrique',$2)")
        .bind(tenant)
        .bind(depts[2])
        .execute(&mut *tx)
        .await?;
    let mut pos_dg = Uuid::nil();
    let mut pos_head = Uuid::nil();
    let mut pos_lead = Uuid::nil();
    for (slot, title, level) in [
        (0, "Directeur général", "Direction"),
        (1, "Chef de département", "Cadre"),
        (2, "Chef d'équipe", "Cadre"),
    ] {
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO positions (tenant_id, title, level) VALUES ($1,$2,$3) RETURNING id",
        )
        .bind(tenant)
        .bind(title)
        .bind(level)
        .fetch_one(&mut *tx)
        .await?;
        match slot {
            0 => pos_dg = id,
            1 => pos_head = id,
            _ => pos_lead = id,
        }
    }
    let mut agent_pos = Vec::new();
    for (title, level, _, _) in AGENT_POSITIONS {
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO positions (tenant_id, title, level) VALUES ($1,$2,$3) RETURNING id",
        )
        .bind(tenant)
        .bind(title)
        .bind(level)
        .fetch_one(&mut *tx)
        .await?;
        agent_pos.push(id);
    }
    let (annual,): (Uuid,) = sqlx::query_as(
        "INSERT INTO leave_types (tenant_id, code, name, days_per_year, requires_balance) VALUES ($1,'ANNUAL','Congé annuel',20,TRUE)
         ON CONFLICT (tenant_id, code) DO UPDATE SET days_per_year = 20 RETURNING id",
    )
    .bind(tenant)
    .fetch_one(&mut *tx)
    .await?;

    // Employés. Indices : 0 = direction ; 1..=heads = chefs de département ; ensuite chefs d'équipe ; le reste = agents.
    let heads = depts.len().min(n.saturating_sub(1));
    let leads = (n / 12).max(1).min(n.saturating_sub(1 + heads));
    let first_agent = 1 + heads + leads;
    struct E {
        id: Uuid,
        matricule: String,
        first: &'static str,
        last: &'static str,
        email: String,
        birth: NaiveDate,
        hire: NaiveDate,
        exit: Option<NaiveDate>,
        status: &'static str,
        ctype: &'static str,
        site: Uuid,
        dept: Uuid,
        pos: Uuid,
        manager: Option<Uuid>,
        user: Option<Uuid>,
        salary: i64,
    }
    let ids: Vec<Uuid> = (0..n).map(|_| Uuid::new_v4()).collect();
    let mut emps: Vec<E> = Vec::with_capacity(n);
    for i in 0..n {
        let (dept_idx, site, pos, manager, band, tier) = if i == 0 {
            (5, sites[0], pos_dg, None, (6000, 9000), 0)
        } else if i <= heads {
            let d = i - 1;
            (
                d,
                sites[d % sites.len()],
                pos_head,
                Some(ids[0]),
                (3500, 5500),
                1,
            )
        } else if i < first_agent {
            let head = 1 + rng.below(heads.max(1));
            let d = (head - 1).min(depts.len() - 1);
            (
                d,
                sites[rng.below(sites.len())],
                pos_lead,
                Some(ids[head]),
                (1800, 3000),
                2,
            )
        } else {
            let lead = 1 + heads + rng.below(leads.max(1));
            let d = emps.get(lead).map_or(0, |l: &E| {
                depts.iter().position(|x| *x == l.dept).unwrap_or(0)
            });
            let p = rng.below(AGENT_POSITIONS.len());
            let (_, _, lo, hi) = AGENT_POSITIONS[p];
            (
                d,
                emps.get(lead).map_or(sites[0], |l| l.site),
                agent_pos[p],
                Some(ids[lead]),
                (lo, hi),
                3,
            )
        };
        let first = FIRST[rng.below(FIRST.len())];
        let last = LAST[rng.below(LAST.len())];
        let hire = if tier == 0 {
            date(2014, 1, 6)
        } else {
            date(2015, 1, 1)
                + Duration::days(rng.range(0, (today - date(2015, 1, 1)).num_days() - 20))
        };
        // Répartition des statuts : 92 % actifs, 3 % en congé, 2 % suspendus, 3 % sortis (jamais la direction).
        let roll = rng.below(100);
        let (status, exit) = match (tier, roll) {
            (0, _) | (1, _) | (_, 0..=91) => ("active", None),
            (_, 92..=94) => ("on_leave", None),
            (_, 95..=96) => ("suspended", None),
            _ => {
                let span = (today - hire).num_days();
                (
                    "exited",
                    Some(hire + Duration::days(if span > 90 { rng.range(60, span) } else { span })),
                )
            }
        };
        let ctype = if tier < 3 {
            "cdi"
        } else {
            match rng.below(100) {
                0..=74 => "cdi",
                75..=89 => "cdd",
                90..=95 => "journalier",
                _ => "stage",
            }
        };
        let seq = i + 1;
        let user = match i {
            0 => None,
            _ if i == 1 => Some(user_ids[4]),
            _ if i == 2 => Some(user_ids[5]),
            _ if i == first_agent => Some(user_ids[6]),
            _ => None,
        };
        emps.push(E {
            id: ids[i],
            matricule: format!("V-{seq:05}"),
            first,
            last,
            email: format!(
                "{}.{}.{seq}@volume.test",
                first.to_lowercase(),
                last.to_lowercase()
            ),
            birth: date(1965, 1, 1) + Duration::days(rng.range(0, 365 * 38)),
            hire,
            exit,
            status,
            ctype,
            site,
            dept: depts[dept_idx.min(depts.len() - 1)],
            pos,
            manager,
            user,
            salary: rng.range(band.0, band.1) / 10 * 10,
        });
    }
    // Les comptes manager et employé doivent pointer vers des fiches actives.
    for k in [1usize, 2] {
        if k < n {
            emps[k].status = "active";
            emps[k].exit = None;
        }
    }
    if first_agent < n {
        emps[first_agent].status = "active";
        emps[first_agent].exit = None;
    }

    sqlx::query(
        "INSERT INTO employees (id, tenant_id, matricule, first_name, last_name, email, birth_date, hire_date, exit_date,
            status, contract_type, site_id, department_id, position_id, manager_id, user_id)
         SELECT * FROM UNNEST($1::uuid[], $2::uuid[], $3::text[], $4::text[], $5::text[], $6::text[], $7::date[], $8::date[],
            $9::date[], $10::text[], $11::text[], $12::uuid[], $13::uuid[], $14::uuid[], $15::uuid[], $16::uuid[])",
    )
    .bind(emps.iter().map(|e| e.id).collect::<Vec<_>>())
    .bind(vec![tenant; n])
    .bind(emps.iter().map(|e| e.matricule.clone()).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.first.to_string()).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.last.to_string()).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.email.clone()).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.birth).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.hire).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.exit).collect::<Vec<Option<NaiveDate>>>())
    .bind(emps.iter().map(|e| e.status.to_string()).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.ctype.to_string()).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.site).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.dept).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.pos).collect::<Vec<_>>())
    .bind(emps.iter().map(|e| e.manager).collect::<Vec<Option<Uuid>>>())
    .bind(emps.iter().map(|e| e.user).collect::<Vec<Option<Uuid>>>())
    .execute(&mut *tx)
    .await?;

    // Rémunération : salaire d'embauche, plus une augmentation pour un tiers des personnes ayant plus d'un an d'ancienneté.
    let (mut c_emp, mut c_sal, mut c_from) = (Vec::new(), Vec::new(), Vec::new());
    for e in &emps {
        c_emp.push(e.id);
        c_sal.push(Decimal::from(e.salary));
        c_from.push(e.hire);
        let raise_date = e.hire + Duration::days(400);
        if raise_date < today && e.exit.is_none_or(|x| x > raise_date) && rng.below(3) == 0 {
            c_emp.push(e.id);
            c_sal.push(Decimal::from(e.salary * (100 + rng.range(5, 20)) / 100));
            c_from.push(raise_date);
        }
    }
    sqlx::query(
        "INSERT INTO employee_compensation (tenant_id, employee_id, base_salary, currency, effective_from)
         SELECT $1, e, s, 'USD', f FROM UNNEST($2::uuid[], $3::numeric[], $4::date[]) AS t(e, s, f)",
    )
    .bind(tenant)
    .bind(&c_emp)
    .bind(&c_sal)
    .bind(&c_from)
    .execute(&mut *tx)
    .await?;

    // Contrats : un par personne ; actif sauf pour les sortis. Les CDD finissent entre -0 et +18 mois pour tester les alertes.
    let (mut k_emp, mut k_type, mut k_start, mut k_end, mut k_prob, mut k_status, mut k_title) = (
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
        Vec::new(),
    );
    let titles: std::collections::HashMap<Uuid, &str> =
        std::iter::once((pos_dg, "Directeur général"))
            .chain([
                (pos_head, "Chef de département"),
                (pos_lead, "Chef d'équipe"),
            ])
            .chain(
                agent_pos
                    .iter()
                    .copied()
                    .zip(AGENT_POSITIONS.iter().map(|p| p.0)),
            )
            .collect();
    for e in &emps {
        let mut end: Option<NaiveDate> = match e.ctype {
            "cdd" => Some(today + Duration::days(rng.range(5, 540))),
            "stage" => Some(e.hire + Duration::days(180)),
            "journalier" => Some(e.hire + Duration::days(rng.range(30, 365))),
            _ => None,
        };
        let status = if e.exit.is_some() {
            "terminated"
        } else {
            "active"
        };
        if let Some(x) = e.exit {
            end = Some(x);
        } else if let Some(x) = end {
            // Les contrats à durée limitée déjà écoulés sont renouvelés : le début avance, la fin reste future.
            if x < today {
                end = Some(today + Duration::days(rng.range(5, 365)));
            }
        }
        let start = e.hire;
        k_emp.push(e.id);
        k_type.push(e.ctype.to_string());
        k_start.push(start);
        k_end.push(end.filter(|x| *x >= start));
        k_prob.push((e.ctype == "cdi" || e.ctype == "cdd").then(|| start + Duration::days(90)));
        k_status.push(status.to_string());
        k_title.push(titles.get(&e.pos).map(|t| t.to_string()));
    }
    // Un CDD sans date de fin est refusé par la base : on le ramène en CDI plutôt que d'inventer une date.
    for i in 0..k_type.len() {
        if k_type[i] == "cdd" && k_end[i].is_none() {
            k_type[i] = "cdi".into();
        }
    }
    sqlx::query(
        "INSERT INTO contracts (tenant_id, employee_id, contract_type, start_date, end_date, probation_end, job_title, status)
         SELECT $1, e, t, s, en, p, j, st FROM
         UNNEST($2::uuid[], $3::text[], $4::date[], $5::date[], $6::date[], $7::text[], $8::text[]) AS x(e, t, s, en, p, j, st)",
    )
    .bind(tenant)
    .bind(&k_emp)
    .bind(&k_type)
    .bind(&k_start)
    .bind(&k_end)
    .bind(&k_prob)
    .bind(&k_title)
    .bind(&k_status)
    .execute(&mut *tx)
    .await?;
    // La colonne employees.contract_type suit le contrat réellement enregistré.
    sqlx::query(
        "UPDATE employees e SET contract_type = c.contract_type FROM contracts c
         WHERE c.employee_id = e.id AND c.tenant_id = e.tenant_id AND e.tenant_id = $1",
    )
    .bind(tenant)
    .execute(&mut *tx)
    .await?;

    // Personnes à charge (historique daté) pour 70 % des employés.
    let (mut d_emp, mut d_n, mut d_from) = (Vec::new(), Vec::new(), Vec::new());
    for e in &emps {
        if rng.below(10) < 7 {
            d_emp.push(e.id);
            d_n.push(rng.range(0, 6) as i16);
            d_from.push(e.hire);
        }
    }
    sqlx::query(
        "INSERT INTO employee_dependents (tenant_id, employee_id, dependents, effective_from)
         SELECT $1, e, d, f FROM UNNEST($2::uuid[], $3::smallint[], $4::date[]) AS t(e, d, f)",
    )
    .bind(tenant)
    .bind(&d_emp)
    .bind(&d_n)
    .bind(&d_from)
    .execute(&mut *tx)
    .await?;

    // Congés : solde 2026 pour les personnes présentes, quelques demandes approuvées, passées, et quelques demandes en attente.
    let present: Vec<&E> = emps.iter().filter(|e| e.exit.is_none()).collect();
    sqlx::query(
        "INSERT INTO leave_balances (tenant_id, employee_id, leave_type_id, year, entitled)
         SELECT $1, e, $2, 2026, 20 FROM UNNEST($3::uuid[]) AS t(e)",
    )
    .bind(tenant)
    .bind(annual)
    .bind(present.iter().map(|e| e.id).collect::<Vec<_>>())
    .execute(&mut *tx)
    .await?;
    let (mut l_emp, mut l_start, mut l_end, mut l_days, mut l_status) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for e in &present {
        let roll = rng.below(100);
        if roll >= 25 {
            continue;
        }
        let days = rng.range(1, 8);
        let (start, status) = if roll < 17 {
            (
                date(2026, 1, 5) + Duration::days(rng.range(0, 250)),
                "approved",
            )
        } else {
            (today + Duration::days(rng.range(10, 90)), "pending")
        };
        let start = if start.weekday() == Weekday::Sat || start.weekday() == Weekday::Sun {
            start + Duration::days(2)
        } else {
            start
        };
        if status == "approved" && start < e.hire.max(date(2026, 1, 1)) {
            continue;
        }
        l_emp.push(e.id);
        l_start.push(start);
        l_end.push(start + Duration::days(days - 1));
        l_days.push(Decimal::from(days));
        l_status.push(status.to_string());
    }
    sqlx::query(
        "INSERT INTO leave_requests (tenant_id, employee_id, leave_type_id, start_date, end_date, days, status)
         SELECT $1, e, $2, s, en, d, st FROM UNNEST($3::uuid[], $4::date[], $5::date[], $6::numeric[], $7::text[]) AS t(e, s, en, d, st)",
    )
    .bind(tenant)
    .bind(annual)
    .bind(&l_emp)
    .bind(&l_start)
    .bind(&l_end)
    .bind(&l_days)
    .bind(&l_status)
    .execute(&mut *tx)
    .await?;

    // Pointage : les 10 derniers jours ouvrés pour 60 % des personnes actives (arrivée 07h30-08h30, 8 h à 9 h de présence).
    sqlx::query(
        "INSERT INTO attendance_settings (tenant_id, timezone) VALUES ($1,'Africa/Lubumbashi')
         ON CONFLICT (tenant_id) DO NOTHING",
    )
    .bind(tenant)
    .execute(&mut *tx)
    .await?;
    let mut days = Vec::new();
    let mut d = today - Duration::days(1);
    while days.len() < 10 {
        if !matches!(d.weekday(), Weekday::Sat | Weekday::Sun) {
            days.push(d);
        }
        d -= Duration::days(1);
    }
    let (mut a_emp, mut a_in, mut a_out): (Vec<Uuid>, Vec<DateTime<Utc>>, Vec<DateTime<Utc>>) =
        (Vec::new(), Vec::new(), Vec::new());
    for e in present.iter().filter(|e| e.status == "active") {
        if rng.below(10) >= 6 {
            continue;
        }
        for day in &days {
            if *day < e.hire || rng.below(20) == 0 {
                continue;
            }
            // Lubumbashi est en UTC+2 sans changement d'heure : 08h00 locales = 06h00 UTC.
            let start = Utc.from_utc_datetime(
                &day.and_time(NaiveTime::from_hms_opt(5, 30, 0).expect("heure")),
            ) + Duration::minutes(rng.range(0, 60));
            a_emp.push(e.id);
            a_in.push(start);
            a_out.push(start + Duration::minutes(rng.range(480, 540)));
        }
    }
    sqlx::query(
        "INSERT INTO attendance_entries (tenant_id, employee_id, clock_in, clock_out, source)
         SELECT $1, e, i, o, 'manual' FROM UNNEST($2::uuid[], $3::timestamptz[], $4::timestamptz[]) AS t(e, i, o)",
    )
    .bind(tenant)
    .bind(&a_emp)
    .bind(&a_in)
    .bind(&a_out)
    .execute(&mut *tx)
    .await?;

    // Jeu de règles de paie DÉMO (jamais approuvable) pour pouvoir lancer des simulations.
    sqlx::query("INSERT INTO payroll_rule_sets (tenant_id, country, name, version, effective_from, params, source, is_demo) VALUES ($1,'CD','Profil DÉMO fictif',1,'2026-01-01',$2,'AUCUNE — valeurs fictives de démonstration',TRUE)")
        .bind(tenant)
        .bind(crate::seed::demo_rule_params())
        .execute(&mut *tx)
        .await?;

    // Formation : un petit catalogue, des sessions passées et à venir, et des inscriptions dans tous les états.
    let mut courses = Vec::new();
    for (code, title, hours, validity) in [
        ("SEC-01", "Sécurité sur site", 7, Some(12)),
        ("SST-02", "Secourisme", 14, Some(24)),
        ("CON-03", "Conduite d'engins", 21, Some(36)),
        ("MAN-04", "Management d'équipe", 16, None),
        ("EXC-05", "Excel pour la gestion", 12, None),
    ] {
        let (id,): (Uuid,) = sqlx::query_as(
            "INSERT INTO training_courses (tenant_id, code, title, duration_hours, validity_months)
             VALUES ($1,$2,$3,$4,$5) RETURNING id",
        )
        .bind(tenant)
        .bind(code)
        .bind(title)
        .bind(Decimal::from(hours))
        .bind(validity)
        .fetch_one(&mut *tx)
        .await?;
        courses.push((id, validity));
    }
    let mut sessions: Vec<(Uuid, NaiveDate, NaiveDate, Option<i32>, bool)> = Vec::new();
    for (ci, (course, validity)) in courses.iter().enumerate() {
        for offset in [-300i64, -120, 25] {
            let start = today + Duration::days(offset + 7 * ci as i64);
            let end = start + Duration::days(2);
            let (id,): (Uuid,) = sqlx::query_as(
                "INSERT INTO training_sessions (tenant_id, course_id, starts_on, ends_on, location, capacity)
                 VALUES ($1,$2,$3,$4,'Salle de formation du siège',30) RETURNING id",
            )
            .bind(tenant)
            .bind(course)
            .bind(start)
            .bind(end)
            .fetch_one(&mut *tx)
            .await?;
            sessions.push((id, start, end, *validity, offset < 0));
        }
    }
    let (mut t_sess, mut t_emp, mut t_status, mut t_done, mut t_valid) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for (sid, start, end, validity, past) in &sessions {
        let mut chosen = std::collections::HashSet::new();
        let want = rng.range(8, 25) as usize;
        while chosen.len() < want.min(present.len()) {
            let e = present[rng.below(present.len())];
            if e.hire > *start || !chosen.insert(e.id) {
                continue;
            }
            let (status, done, valid) = if *past {
                match rng.below(10) {
                    0 => ("absent", None, None),
                    1 => ("cancelled", None, None),
                    _ => (
                        "attended",
                        Some(*end),
                        validity.map(|m| *end + Duration::days(i64::from(m) * 30)),
                    ),
                }
            } else {
                match rng.below(10) {
                    0..=3 => ("requested", None, None),
                    4..=8 => ("approved", None, None),
                    _ => ("rejected", None, None),
                }
            };
            t_sess.push(*sid);
            t_emp.push(e.id);
            t_status.push(status.to_string());
            t_done.push(done);
            t_valid.push(valid);
        }
    }
    sqlx::query(
        "INSERT INTO training_enrollments (tenant_id, session_id, employee_id, status, completed_on, valid_until)
         SELECT $1, s, e, st, c, v FROM UNNEST($2::uuid[], $3::uuid[], $4::text[], $5::date[], $6::date[]) AS t(s, e, st, c, v)",
    )
    .bind(tenant)
    .bind(&t_sess)
    .bind(&t_emp)
    .bind(&t_status)
    .bind(&t_done)
    .bind(&t_valid)
    .execute(&mut *tx)
    .await?;

    tx.commit().await?;
    Ok(())
}
