-- Create the auth schema for GoTrue
CREATE SCHEMA IF NOT EXISTS auth;

-- GoTrue migration scripts reference the standard postgres superuser role.
-- Create it as a superuser if it doesn't exist.
DO $$ BEGIN
  IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'postgres') THEN
    CREATE ROLE postgres WITH LOGIN SUPERUSER PASSWORD 'postgres';
  END IF;
END $$;
